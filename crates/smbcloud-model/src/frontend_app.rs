//! The names these types had while an app was called a "frontend app".

pub use crate::app::{AppType, DeployRepo, DeployRepoCreate, RepoKind};

#[deprecated(note = "use `app::App`")]
pub type FrontendApp = crate::app::App;
#[deprecated(note = "use `app::AppCreate`")]
pub type FrontendAppCreate = crate::app::AppCreate;
#[deprecated(note = "use `app::AppDeployment`")]
pub type FrontendAppDeployment = crate::app::AppDeployment;
