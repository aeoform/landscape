use landscape_common::database::error::DbError;
use landscape_common::domain::wan::link::{PortalProfile, WanLinkConfigError, WanLinkPortalConfig};
use sea_orm::{
    ColumnTrait, DatabaseConnection, DatabaseTransaction, EntityTrait, QueryFilter, QuerySelect,
};

use super::entity::{ActiveModel, Column, Entity, Model};
use crate::repository::{TryFromModel, decode_json};
use crate::validator::{RepoValidator, reject};
use crate::wan_link::entity as wan;
use crate::{DBId, DBJson};

#[derive(Clone)]
pub struct PortalProfileRepository {
    db: DatabaseConnection,
}

impl PortalProfileRepository {
    pub fn new(db: DatabaseConnection) -> Self {
        Self { db }
    }
}

crate::impl_repository!(PortalProfileRepository, Model, Entity, ActiveModel, PortalProfile, DBId);

pub(crate) async fn validate_binding(
    txn: &DatabaseTransaction,
    binding: &WanLinkPortalConfig,
) -> Result<(), DbError> {
    let Some(id) = binding.profile_id else {
        return Ok(());
    };
    let model = Entity::find_by_id(id)
        .one(txn)
        .await
        .map_err(DbError::database)?
        .ok_or_else(|| reject(WanLinkConfigError::PortalProfileNotFound { id }))?;
    PortalProfile::try_from_model(model)?.validate_binding(binding).map_err(reject)
}

// Disabled links retain their selection, so they also protect the profile from deletion.
async fn bindings(
    txn: &DatabaseTransaction,
    id: DBId,
) -> Result<Vec<(String, WanLinkPortalConfig)>, DbError> {
    let rows = wan::Entity::find()
        .select_only()
        .columns([wan::Column::Name, wan::Column::AttachIfaceName, wan::Column::Portal])
        .into_tuple::<(String, String, DBJson)>()
        .all(txn)
        .await
        .map_err(DbError::database)?;
    let mut result = Vec::new();
    for (name, iface, value) in rows {
        let binding: WanLinkPortalConfig = decode_json(value, "portal")?;
        if binding.profile_id == Some(id) {
            result.push((if name.is_empty() { iface } else { name }, binding));
        }
    }
    Ok(result)
}

#[async_trait::async_trait]
impl RepoValidator<PortalProfile> for PortalProfileRepository {
    fn missing(&self, config: &PortalProfile) -> DbError {
        reject(WanLinkConfigError::PortalProfileNotFound { id: config.id })
    }

    async fn check_zone(&self, _: &DatabaseTransaction, _: &PortalProfile) -> Result<(), DbError> {
        Ok(())
    }

    async fn normalize(
        &self,
        _: &DatabaseTransaction,
        config: &mut PortalProfile,
    ) -> Result<(), DbError> {
        config.name = config.name.trim().to_owned();
        Ok(())
    }

    async fn validate_snapshot(
        &self,
        txn: &DatabaseTransaction,
        config: &PortalProfile,
    ) -> Result<(), DbError> {
        if Entity::find()
            .filter(Column::Name.eq(&config.name))
            .filter(Column::Id.ne(config.id))
            .one(txn)
            .await
            .map_err(DbError::database)?
            .is_some()
        {
            return Err(reject(WanLinkConfigError::PortalProfileConflict {
                name: config.name.clone(),
            }));
        }
        Ok(())
    }

    async fn validate_cross(
        &self,
        txn: &DatabaseTransaction,
        config: &mut PortalProfile,
    ) -> Result<(), DbError> {
        for (_, binding) in bindings(txn, config.id).await? {
            config.validate_binding(&binding).map_err(reject)?;
        }
        Ok(())
    }

    async fn before_delete(
        &self,
        txn: &DatabaseTransaction,
        old: &PortalProfile,
    ) -> Result<(), DbError> {
        let links: Vec<_> =
            bindings(txn, old.id).await?.into_iter().map(|(name, _)| name).collect();
        if !links.is_empty() {
            return Err(reject(WanLinkConfigError::PortalProfileInUse { links: links.join(", ") }));
        }
        Ok(())
    }
}
