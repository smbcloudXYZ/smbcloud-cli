use {
    serde::{Deserialize, Serialize},
    smbcloud_model::project::Project,
};

/// smbCloud config from the .smb/config.toml file.
#[derive(Deserialize, Serialize)]
pub struct Config {
    pub name: String,
    pub description: Option<String>,
    pub project: Project,
    pub projects: Option<Vec<Project>>,
}

impl Config {
    /// The first target whose `app_id` and `frontend_app_id` disagree. Deploying
    /// either one would be a guess.
    pub fn app_id_conflict(&self) -> Option<String> {
        std::iter::once(&self.project)
            .chain(self.projects.iter().flatten())
            .find(|project| project.has_conflicting_app_ids())
            .map(|project| {
                format!(
                    "app_id and frontend_app_id of '{}' in .smb/config.toml name different apps. Keep one.",
                    project.name
                )
            })
    }

    pub fn ssh_key_path(&self, user_id: i32) -> String {
        // Use the dirs crate to get the home directory
        let home = dirs::home_dir().expect("Could not determine home directory");
        let key_path = home.join(".ssh").join(format!("id_{}@smbcloud", user_id));
        let key_path_str = key_path.to_string_lossy().to_string();
        println!("Use key path: {}", key_path_str);
        key_path_str
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(ids: &str) -> Config {
        toml::from_str(&format!(
            "name = \"x\"\n[project]\nid = 1\nname = \"web\"\nrunner = 0\n\
             deployment_method = 0\n{ids}"
        ))
        .expect("config parses")
    }

    #[test]
    fn either_name_of_the_app_id_is_read() {
        for ids in ["app_id = \"one\"", "frontend_app_id = \"one\""] {
            let config = config(ids);
            assert_eq!(
                config.project.deploy_app_id().as_deref(),
                Some("one"),
                "{ids}"
            );
            assert_eq!(config.app_id_conflict(), None, "{ids}");
        }
    }

    #[test]
    fn both_names_are_fine_while_they_agree() {
        let same = config("app_id = \"ABC\"\nfrontend_app_id = \"abc\"");
        assert_eq!(same.app_id_conflict(), None);

        let different = config("app_id = \"one\"\nfrontend_app_id = \"two\"");
        let message = different.app_id_conflict().expect("a conflict");
        assert!(message.contains("'web'"), "{message}");
    }
}
