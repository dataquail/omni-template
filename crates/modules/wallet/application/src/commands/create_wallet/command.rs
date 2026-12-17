use kernel::ddd::{OrganizationId, PersistenceUnavailable};
use omni_cqrs::{Message, Write};
use serde::{Deserialize, Serialize};

/// Creates a freshly created organization's wallet. Only the organization event adapter
/// dispatches it: a wallet exists because an organization does.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateWalletCommand {
    pub organization_id: OrganizationId,
}

impl Message for CreateWalletCommand {
    type Side = Write;
    const TAG: &'static str = "CreateWalletCommand";
    type Success = ();
    type Failure = PersistenceUnavailable;
}

#[cfg(any(test, feature = "testing"))]
mod samples {
    use kernel::ddd::OrganizationId;
    use omni_cqrs::testing::Sample;
    use uuid::Uuid;

    use super::CreateWalletCommand;

    impl Sample for CreateWalletCommand {
        fn samples() -> Vec<Self> {
            vec![Self {
                organization_id: OrganizationId::new(Uuid::from_u128(1)),
            }]
        }
    }
}
