use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

/// Shop-oriented RBAC roles enforced server-side on every authenticated endpoint.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    /// Full shop administration: settings, billing, team invites, and dispatch.
    Owner,
    /// Office staff: dispatch board, customers, requests, equipment, billing prep.
    Dispatcher,
    /// Field crew lead: crew stop view, checklists, field notes, status updates, equipment checkout.
    CrewLead,
    /// Field technician: crew stop view, checklists, field notes, status updates.
    Tech,
}

impl Role {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Owner => "owner",
            Self::Dispatcher => "dispatcher",
            Self::CrewLead => "crew_lead",
            Self::Tech => "tech",
        }
    }

    pub fn parse_db(raw: &str) -> Option<Self> {
        match raw {
            "owner" => Some(Self::Owner),
            "dispatcher" => Some(Self::Dispatcher),
            "crew_lead" => Some(Self::CrewLead),
            "tech" => Some(Self::Tech),
            _ => None,
        }
    }

    pub const fn is_office_staff(self) -> bool {
        matches!(self, Self::Owner | Self::Dispatcher)
    }

    pub const fn can_manage_users(self) -> bool {
        matches!(self, Self::Owner)
    }
}
