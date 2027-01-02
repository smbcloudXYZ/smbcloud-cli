#!/usr/bin/env bash
#
# Reruns workflow runs that failed only because GitHub never gave a job a
# hosted runner, as long as nothing newer has replaced them. Such a job ends as
# cancelled, with no steps and a "not acquired by Runner" annotation, so a job
# timeout never sees it.
#
#   scripts/retry-lost-runners.sh            # rerun what qualifies
#   DRY_RUN=1 scripts/retry-lost-runners.sh  # only say what would be rerun
#
# REPO and SINCE (an ISO 8601 UTC time, default 24 hours ago) can be set too.

set -euo pipefail

REPO="${REPO:-${GITHUB_REPOSITORY:-smbcloudXYZ/smbcloud-cli}}"
MAX_ATTEMPT=3
LOST_MESSAGE="not acquired by Runner"
# Only reports whether the other jobs passed, so it fails along with them.
SUMMARY_JOB="CI status"

# Returns 0 when the jobs at the given API path include a lost one and no other
# job failed, 1 when they do not, and 2 when GitHub could not be asked.
lost_runner_only() {
    local jobs lost=0 id steps conclusion name messages

    jobs="$(gh api --paginate "$1?per_page=100" --jq '
        .jobs[]
        | select(.conclusion != "success" and .conclusion != "skipped")
        | [.id, (.steps | length), .conclusion, .name]
        | @tsv')" || return 2

    while IFS=$'\t' read -r id steps conclusion name; do
        [[ -n "$id" ]] || continue
        # A summary job with no steps never ran, so it may itself be lost.
        [[ "$name" == "$SUMMARY_JOB" && "$steps" != 0 ]] && continue
        [[ "$conclusion" == cancelled && "$steps" == 0 ]] || return 1
        messages="$(gh api "repos/$REPO/check-runs/$id/annotations" --jq '.[].message')" || return 2
        [[ "$messages" == *"$LOST_MESSAGE"* ]] || return 1
        lost=1
    done <<<"$jobs"

    [[ "$lost" == 1 ]]
}

# The highest version tag. Not the latest GitHub release, which does not exist
# yet while the first workflows of a release are running.
latest_version_tag() {
    gh api --paginate "repos/$REPO/git/matching-refs/tags/v" --jq '.[].ref' |
        sed -n 's|^refs/tags/\(v[0-9]*\.[0-9]*\.[0-9]*\)$|\1|p' |
        sort -V |
        tail -n 1
}

# Returns 0 when rerunning the run cannot overwrite or cancel anything newer,
# 1 when it could, and 2 when GitHub could not be asked.
still_current() {
    local event="$1" path="$2" branch="$3" sha="$4" latest tip heads

    if [[ "$event" == pull_request ]]; then
        # A rerun joins the concurrency group of its pull request, where an
        # outdated commit would cancel the run of the newer one.
        heads="$(gh api --paginate "repos/$REPO/pulls?state=open&per_page=100" \
            --jq '.[].head.sha')" || return 2
        grep -qx "$sha" <<<"$heads"
    elif [[ "$path" == .github/workflows/release-* ]]; then
        # An older release rerun would publish over the newer one.
        latest="$(latest_version_tag)" || return 2
        [[ "$branch" == "$latest" ]]
    else
        tip="$(gh api "repos/$REPO/git/matching-refs/heads/$branch" \
            --jq ".[] | select(.ref == \"refs/heads/$branch\") | .object.sha")" || return 2
        [[ "$sha" == "$tip" ]]
    fi
}

main() {
    local since runs id attempt event path branch sha name status unchecked=0

    # GNU date on the runner, BSD date on a Mac.
    since="${SINCE:-$(date -u -d '24 hours ago' +%Y-%m-%dT%H:%M:%SZ 2>/dev/null ||
        date -u -v-24H +%Y-%m-%dT%H:%M:%SZ)}"

    runs="$(gh api --paginate "repos/$REPO/actions/runs?status=failure&created=%3E%3D$since&per_page=100" \
        --jq '.workflow_runs[] | [.id, .run_attempt, .event, .path, .head_branch // "-", .head_sha, .name] | @tsv')"

    while IFS=$'\t' read -r id attempt event path branch sha name; do
        [[ -n "$id" ]] || continue
        ((attempt <= MAX_ATTEMPT)) || continue

        status=0
        lost_runner_only "repos/$REPO/actions/runs/$id/jobs" || status=$?
        if ((status == 0)); then
            still_current "$event" "$path" "$branch" "$sha" || status=$?
        fi
        if ((status == 2)); then
            echo "::warning::could not check $id ($name)"
            unchecked=1
        fi
        ((status == 0)) || continue

        if [[ -n "${DRY_RUN:-}" ]]; then
            echo "would rerun $id ($name, attempt $attempt)"
        elif gh run rerun "$id" --failed --repo "$REPO"; then
            echo "reran $id ($name, attempt $attempt)"
        else
            echo "::warning::could not rerun $id ($name)"
        fi
    done <<<"$runs"

    # Fail the job, or a lost permission would leave it green and doing nothing.
    return "$unchecked"
}

# Sourcing the file gives the functions without running anything.
if [[ "${BASH_SOURCE[0]}" == "$0" ]]; then
    main
fi
