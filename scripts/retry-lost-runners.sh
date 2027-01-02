#!/usr/bin/env bash
#
# Reruns workflow runs that failed only because GitHub never gave a job a
# hosted runner. Such a job ends as cancelled, with no steps and a "not
# acquired by Runner" annotation, so a job timeout never sees it.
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

# Succeeds when the jobs at the given API path include a lost one and no other
# job failed.
lost_runner_only() {
    local jobs lost=0 id steps conclusion name messages

    jobs="$(gh api --paginate "$1?per_page=100" --jq '
        .jobs[]
        | select(.conclusion != "success" and .conclusion != "skipped")
        | [.id, (.steps | length), .conclusion, .name]
        | @tsv')" || return 1

    while IFS=$'\t' read -r id steps conclusion name; do
        [[ -n "$id" && "$name" != "$SUMMARY_JOB" ]] || continue
        [[ "$conclusion" == cancelled && "$steps" == 0 ]] || return 1
        messages="$(gh api "repos/$REPO/check-runs/$id/annotations" --jq '.[].message')" || return 1
        [[ "$messages" == *"$LOST_MESSAGE"* ]] || return 1
        lost=1
    done <<<"$jobs"

    [[ "$lost" == 1 ]]
}

main() {
    local since runs open_heads id attempt event sha name

    # GNU date on the runner, BSD date on a Mac.
    since="${SINCE:-$(date -u -d '24 hours ago' +%Y-%m-%dT%H:%M:%SZ 2>/dev/null ||
        date -u -v-24H +%Y-%m-%dT%H:%M:%SZ)}"

    runs="$(gh api --paginate "repos/$REPO/actions/runs?status=failure&created=%3E%3D$since&per_page=100" \
        --jq '.workflow_runs[] | [.id, .run_attempt, .event, .head_sha, .name] | @tsv')"
    open_heads="$(gh api --paginate "repos/$REPO/pulls?state=open&per_page=100" --jq '.[].head.sha')"

    while IFS=$'\t' read -r id attempt event sha name; do
        [[ -n "$id" ]] || continue
        ((attempt <= MAX_ATTEMPT)) || continue
        # A rerun joins the concurrency group of its pull request, where an
        # outdated commit would cancel the run of the newer one.
        if [[ "$event" == pull_request ]] && ! grep -qx "$sha" <<<"$open_heads"; then
            continue
        fi
        lost_runner_only "repos/$REPO/actions/runs/$id/jobs" || continue

        if [[ -n "${DRY_RUN:-}" ]]; then
            echo "would rerun $id ($name, attempt $attempt)"
        elif gh run rerun "$id" --failed --repo "$REPO"; then
            echo "reran $id ($name, attempt $attempt)"
        else
            echo "::warning::could not rerun $id ($name)"
        fi
    done <<<"$runs"
}

# Sourcing the file gives lost_runner_only without running anything.
if [[ "${BASH_SOURCE[0]}" == "$0" ]]; then
    main
fi
