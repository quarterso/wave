//! What somebody can have, as the business plan has it. Prices are not here: they are the seller's, and not decided.
//!
//! One rule stands above all plans: an app opens, shows, edits and saves the files of a person with any plan and with
//! none. A plan never holds somebody's work back.

use crate::Claims;

/// The apps by the names that they have in a licence.
pub const APPS: [&str; 5] = ["kernel", "voltage", "pilot", "statics", "entropy"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Plan {
    /// One app for one person.
    App,
    /// Every app for one person.
    All,
    /// Every app for a team, with a number of seats.
    Team,
    /// Every app for students, teachers and clubs, free.
    Student,
    /// Every app for a team for 30 days, with our help: "one review of your whole machine".
    Project,
}

impl Plan {
    pub const ALL: [Plan; 5] = [Plan::App, Plan::All, Plan::Team, Plan::Student, Plan::Project];

    pub fn id(self) -> &'static str {
        match self { Plan::App => "app", Plan::All => "all", Plan::Team => "team", Plan::Student => "student", Plan::Project => "project" }
    }

    pub fn of(id: &str) -> Option<Plan> {
        Plan::ALL.into_iter().find(|p| p.id() == id)
    }

    /// As a person reads it.
    pub fn name(self) -> &'static str {
        match self { Plan::App => "One app", Plan::All => "All apps", Plan::Team => "Team", Plan::Student => "Students and teachers", Plan::Project => "Project of 30 days" }
    }

    /// Whether a team holds it, and not a person alone.
    pub fn for_team(self) -> bool {
        matches!(self, Plan::Team | Plan::Project)
    }

    /// What stands in the licence: "app:voltage", or "app:*" for every app, also for those that are still to come.
    pub fn features(self, app: Option<&str>) -> Vec<String> {
        match (self, app) {
            (Plan::App, Some(a)) if APPS.contains(&a) => vec![format!("app:{a}")],
            (Plan::App, _) => vec![],
            _ => vec!["app:*".into()],
        }
    }
}

/// Whether a licence is for this app.
pub fn covers(c: &Claims, app: &str) -> bool {
    c.features.iter().any(|f| f == "app:*" || f.strip_prefix("app:") == Some(app))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plan_says_which_apps_it_is_for() {
        assert_eq!(Plan::App.features(Some("pilot")), ["app:pilot"]);
        assert!(Plan::App.features(Some("other")).is_empty() && Plan::App.features(None).is_empty());
        for p in Plan::ALL {
            assert_eq!(Plan::of(p.id()), Some(p));
            assert_eq!(p.features(None) == ["app:*"], p != Plan::App);
        }
    }
}
