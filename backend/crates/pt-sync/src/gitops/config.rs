use std::collections::{HashMap, HashSet};

use pt_store::sqlx::{PgPool, Row};

use crate::Worker;

#[derive(Debug, Clone)]
pub struct ComponentConfig {
    pub id: uuid::Uuid,
    pub project_id: uuid::Uuid,
    pub git_scheme: String,
    pub git_host: String,
    pub git_port: i32,
    pub git_path: String,
    pub ssh_user: Option<String>,
    pub branch: String,
    pub sync_enabled: bool,
}

#[derive(Debug, Clone)]
pub struct ProjectInfo {
    pub id: uuid::Uuid,
    pub source_locale: String,
    pub reference_locale: Option<String>,
    pub target_locales: HashSet<String>,
    pub all_locales: HashSet<String>,
}

#[derive(Debug, Clone)]
pub struct ResourceGroup {
    pub id: uuid::Uuid,
    pub name: String,
    pub files: HashMap<String, String>,
}

pub async fn load_project_info(pool: &PgPool, project_id: uuid::Uuid) -> Result<ProjectInfo, sqlx::Error> {
    let row = sqlx::query(
        "SELECT source_locale, reference_locale FROM projects WHERE id = $1",
    )
    .bind(project_id)
    .fetch_one(pool)
    .await?;
    let source_locale: String = Row::try_get(&row, "source_locale")?;
    let reference_locale: Option<String> = Row::try_get(&row, "reference_locale")?;
    let locale_rows = sqlx::query(
        "SELECT locale, is_target FROM project_locales WHERE project_id = $1",
    )
    .bind(project_id)
    .fetch_all(pool)
    .await?;
    let mut target_locales = HashSet::new();
    let mut all_locales = HashSet::new();
    for lrow in locale_rows {
        let locale: String = Row::try_get(&lrow, "locale")?;
        let is_target: bool = Row::try_get(&lrow, "is_target")?;
        if is_target {
            target_locales.insert(locale.clone());
        }
        all_locales.insert(locale);
    }
    Ok(ProjectInfo {
        id: project_id,
        source_locale,
        reference_locale,
        target_locales,
        all_locales,
    })
}

pub async fn load_resource_groups(
    pool: &PgPool,
    component_id: uuid::Uuid,
) -> Result<Vec<ResourceGroup>, sqlx::Error> {
    let rows = sqlx::query(
        r#"
        SELECT rg.id, rg.name, rgf.locale, rgf.repo_path
        FROM resource_groups rg
        LEFT JOIN resource_group_files rgf ON rgf.group_id = rg.id
        WHERE rg.component_id = $1
        ORDER BY rg.name ASC, rg.id ASC, rgf.locale ASC
        "#,
    )
    .bind(component_id)
    .fetch_all(pool)
    .await?;
    let mut groups: Vec<ResourceGroup> = Vec::new();
    let mut index: HashMap<uuid::Uuid, usize> = HashMap::new();
    for row in rows {
        let group_id: uuid::Uuid = Row::try_get(&row, "id")?;
        let idx = *index.entry(group_id).or_insert_with(|| {
            let pos = groups.len();
            groups.push(ResourceGroup {
                id: group_id,
                name: Row::try_get(&row, "name").unwrap_or_default(),
                files: HashMap::new(),
            });
            pos
        });
        let locale: Option<String> = Row::try_get(&row, "locale")?;
        let path: Option<String> = Row::try_get(&row, "repo_path")?;
        if let (Some(locale), Some(path)) = (locale, path) {
            groups[idx].files.insert(locale, path);
        }
    }
    Ok(groups)
}

pub async fn load_known_hosts(
    worker: &Worker,
    host: &str,
    port: i32,
) -> Result<String, sqlx::Error> {
    let mut out = worker.static_known_hosts.clone();
    if !out.is_empty() && !out.ends_with('\n') {
        out.push('\n');
    }
    let rows = sqlx::query(
        r#"
        SELECT host, port, key_type, public_key
        FROM git_host_keys
        WHERE host = $1 AND port = $2
        ORDER BY key_type ASC
        "#,
    )
    .bind(host)
    .bind(port)
    .fetch_all(&worker.pool)
    .await?;
    for row in rows {
        let host: String = Row::try_get(&row, "host")?;
        let port: i32 = Row::try_get(&row, "port")?;
        let key_type: String = Row::try_get(&row, "key_type")?;
        let public_key: String = Row::try_get(&row, "public_key")?;
        if !valid_known_host_key(&key_type, &public_key) {
            continue;
        }
        if port == 22 {
            out.push_str(&format!("{host} {key_type} {public_key}\n"));
        } else {
            out.push_str(&format!("[{host}]:{port} {key_type} {public_key}\n"));
        }
    }
    Ok(out)
}

fn valid_known_host_key(key_type: &str, public_key: &str) -> bool {
    matches!(
        key_type,
        "ssh-ed25519"
            | "ssh-rsa"
            | "ecdsa-sha2-nistp256"
            | "ecdsa-sha2-nistp384"
            | "ecdsa-sha2-nistp521"
            | "sk-ssh-ed25519@openssh.com"
            | "sk-ecdsa-sha2-nistp256@openssh.com"
    ) && !public_key.is_empty()
        && public_key.len() <= 8192
        && public_key
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/' | b'='))
}

pub fn known_hosts_has(host: &str, port: i32, known_hosts: &str) -> bool {
    let prefix = if port == 22 {
        format!("{host} ")
    } else {
        format!("[{host}]:{port} ")
    };
    known_hosts
        .lines()
        .any(|line| line.trim_start().starts_with(&prefix))
}
