use kernel::ddd::{PersistenceUnavailable, UserId};
use omni_cqrs::{Message, Read};
use serde::{Deserialize, Serialize};

use crate::queries::find_users::query::UserView;

/// Batched lookup by id, for enriching another module's rows without a cross-schema join. Ids with
/// no user are omitted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FindUsersByIdsQuery {
    pub ids: Vec<UserId>,
}

impl Message for FindUsersByIdsQuery {
    type Side = Read;
    const TAG: &'static str = "FindUsersByIdsQuery";
    type Success = Vec<UserView>;
    type Failure = PersistenceUnavailable;
}

#[cfg(any(test, feature = "testing"))]
mod samples {
    use kernel::ddd::UserId;
    use omni_cqrs::testing::Sample;
    use uuid::Uuid;

    use super::FindUsersByIdsQuery;

    impl Sample for FindUsersByIdsQuery {
        fn samples() -> Vec<Self> {
            vec![
                Self { ids: Vec::new() },
                Self {
                    ids: vec![UserId::new(Uuid::from_u128(1))],
                },
            ]
        }
    }
}
