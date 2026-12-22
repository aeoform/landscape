use crate::repository::{TryFromModel, UpdateActiveModel, decode_json};
use crate::{DBId, DBJson, DBTimestamp};
use landscape_common::database::error::DbError;
use landscape_common::domain::wan::link::PortalProfile;
use sea_orm::{ActiveValue::Set, entity::prelude::*};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "portal_profiles")]
#[cfg_attr(feature = "postgres", sea_orm(schema_name = "public"))]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub id: DBId,
    pub name: String,
    pub remark: Option<String>,
    pub probe: DBJson,
    pub login: DBJson,
    pub keepalive: Option<DBJson>,
    pub logout: Option<DBJson>,
    pub update_at: DBTimestamp,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}

impl TryFromModel<Model> for PortalProfile {
    fn try_from_model(entity: Model) -> Result<Self, DbError> {
        Ok(Self {
            id: entity.id,
            name: entity.name,
            remark: entity.remark,
            probe: decode_json(entity.probe, "probe")?,
            login: decode_json(entity.login, "login")?,
            keepalive: entity.keepalive.map(|v| decode_json(v, "keepalive")).transpose()?,
            logout: entity.logout.map(|v| decode_json(v, "logout")).transpose()?,
            update_at: entity.update_at,
        })
    }
}

impl From<PortalProfile> for ActiveModel {
    fn from(val: PortalProfile) -> Self {
        let mut active = ActiveModel { id: Set(val.id), ..Default::default() };
        val.update(&mut active);
        active
    }
}

impl UpdateActiveModel<ActiveModel> for PortalProfile {
    fn update(self, active: &mut ActiveModel) {
        active.name = Set(self.name);
        active.remark = Set(self.remark);
        active.probe = Set(serde_json::json!(self.probe));
        active.login = Set(serde_json::json!(self.login));
        active.keepalive = Set(self.keepalive.map(|v| serde_json::json!(v)));
        active.logout = Set(self.logout.map(|v| serde_json::json!(v)));
        active.update_at = Set(self.update_at);
    }
}
