use crate::{
    error::{AppError, Result},
    model::{Character, Manifest},
};
use base64::{engine::general_purpose::STANDARD, Engine};
use std::{fs, path::Path};

const MAX_SPRITE_BYTES: u64 = 16 * 1024 * 1024;
const MAX_MANIFEST_BYTES: u64 = 256 * 1024;

/// 编译时嵌入内置角色素材，运行时再加载用户导入的角色目录。
pub fn load_all(imported: &Path) -> Result<Vec<Character>> {
    let mut characters = vec![
        from_bytes(
            include_bytes!("../../resources/characters/blue-whale-mini/pet.json"),
            include_bytes!("../../resources/characters/blue-whale-mini/spritesheet.png"),
        )?,
        from_bytes(
            include_bytes!("../../resources/characters/blue-bubble/pet.json"),
            include_bytes!("../../resources/characters/blue-bubble/spritesheet.png"),
        )?,
    ];
    for entry in fs::read_dir(imported)? {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
            let character = read_package(&entry.path())?;
            if characters
                .iter()
                .any(|c| c.manifest.id == character.manifest.id)
            {
                return Err(AppError::Validation(
                    "角色包 ID 重复，请检查导入目录。".into(),
                ));
            }
            characters.push(character);
        }
    }
    Ok(characters)
}

/// 导入只接受单目录 PNG 角色包，不递归复制文件，不允许链接或路径穿越。
pub fn read_package(directory: &Path) -> Result<Character> {
    let manifest_bytes = limited_read(&directory.join("pet.json"), MAX_MANIFEST_BYTES)?;
    let manifest: Manifest = serde_json::from_slice(&manifest_bytes)?;
    validate(&manifest)?;
    let image = limited_read(&directory.join(&manifest.sprite_sheet), MAX_SPRITE_BYTES)?;
    from_bytes(&manifest_bytes, &image)
}

/// 将已验证的角色写入临时目录后整体移动，失败时不会留下半个角色包。
pub fn import(directory: &Path, destination: &Path, existing: &[Character]) -> Result<Character> {
    let character = read_package(directory)?;
    if existing
        .iter()
        .any(|c| c.manifest.id == character.manifest.id)
    {
        return Err(AppError::Validation(
            "已存在相同 ID 的角色，请先修改 pet.json。".into(),
        ));
    }
    let target = destination.join(&character.manifest.id);
    if target.exists() {
        return Err(AppError::Validation("角色目录已存在。".into()));
    }
    let staging = tempfile::tempdir_in(destination)?;
    // 使用读取快照写入，避免校验后再次读取源目录产生竞态。
    fs::write(
        staging.path().join("pet.json"),
        serde_json::to_vec_pretty(&character.manifest)?,
    )?;
    let image = character
        .sprite_url
        .strip_prefix("data:image/png;base64,")
        .ok_or(AppError::State)?;
    let bytes = STANDARD.decode(image).map_err(|_| AppError::State)?;
    fs::write(staging.path().join(&character.manifest.sprite_sheet), bytes)?;
    fs::rename(staging.path(), target)?;
    Ok(character)
}

/// 通过已打开文件读取并限制体积，拒绝符号链接和特殊文件。
fn limited_read(path: &Path, limit: u64) -> Result<Vec<u8>> {
    let meta = fs::symlink_metadata(path)?;
    if !meta.is_file() || meta.len() > limit {
        return Err(AppError::Validation("角色文件无效或体积过大。".into()));
    }
    use std::io::Read;
    let mut data = Vec::new();
    fs::File::open(path)?
        .take(limit + 1)
        .read_to_end(&mut data)?;
    if data.len() as u64 > limit {
        return Err(AppError::Validation("角色文件体积过大。".into()));
    }
    Ok(data)
}

fn from_bytes(manifest: &[u8], image: &[u8]) -> Result<Character> {
    let manifest: Manifest = serde_json::from_slice(manifest)?;
    validate(&manifest)?;
    // 限制 PNG 尺寸，避免压缩图片导致 WebView 过量分配内存。
    if image.len() < 24 || !image.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Err(AppError::Validation("精灵图必须是 PNG 图片。".into()));
    }
    let width = u32::from_be_bytes(image[16..20].try_into().unwrap());
    let height = u32::from_be_bytes(image[20..24].try_into().unwrap());
    if width == 0
        || height == 0
        || width > 8192
        || height > 8192
        || width as u64 * height as u64 > 32_000_000
        || width % manifest.grid.columns as u32 != 0
        || height % manifest.grid.rows as u32 != 0
    {
        return Err(AppError::Validation(
            "图片尺寸过大或不能按网格均分。".into(),
        ));
    }
    // 限制尺寸后完整解码，拒绝只有伪造 PNG 头部或损坏数据的角色图。
    tauri::image::Image::from_bytes(image)
        .map_err(|_| AppError::Validation("PNG 图片数据损坏，无法导入。".into()))?;
    Ok(Character {
        manifest,
        sprite_url: format!("data:image/png;base64,{}", STANDARD.encode(image)),
    })
}

/// 限制 ID、文件名、帧索引和帧间隔，防止不可信角色包越界或高频刷新。
pub fn validate(m: &Manifest) -> Result<()> {
    if m.id.is_empty()
        || m.id.len() > 64
        || !m
            .id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')
    {
        return Err(AppError::Validation(
            "角色 ID 只能包含字母、数字、短横线和下划线。".into(),
        ));
    }
    if m.sprite_sheet.is_empty()
        || m.sprite_sheet.contains(['/', '\\', ':'])
        || !m.sprite_sheet.ends_with(".png")
    {
        return Err(AppError::Validation(
            "PNG 精灵图必须直接放在角色目录中。".into(),
        ));
    }
    let cells = m.grid.columns.checked_mul(m.grid.rows).unwrap_or(0);
    let valid_duration = |v: f64| v.is_finite() && (0.04..=10.0).contains(&v);
    if m.grid.columns == 0
        || m.grid.rows == 0
        || cells == 0
        || cells > 1024
        || !valid_duration(m.frame_duration)
        || m.walk_frame_duration.is_some_and(|v| !valid_duration(v))
        || m.state_frames.is_empty()
        || !m.state_frames.contains_key("idle")
        || m.state_frames.values().any(|frames| {
            frames.is_empty() || frames.len() > 4096 || frames.iter().any(|&i| i >= cells)
        })
    {
        return Err(AppError::Validation(
            "角色网格、动画帧或帧间隔无效。".into(),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn manifest() -> Manifest {
        serde_json::from_slice(include_bytes!(
            "../../resources/characters/blue-whale-mini/pet.json"
        ))
        .unwrap()
    }
    #[test]
    fn bundled_resources_and_import_are_compatible() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(load_all(dir.path()).unwrap().len(), 2);
        let source = tempfile::tempdir().unwrap();
        let mut m = manifest();
        m.id = "test-character".into();
        fs::write(
            source.path().join("pet.json"),
            serde_json::to_vec(&m).unwrap(),
        )
        .unwrap();
        fs::write(
            source.path().join("spritesheet.png"),
            include_bytes!("../../resources/characters/blue-whale-mini/spritesheet.png"),
        )
        .unwrap();
        let c = import(source.path(), dir.path(), &[]).unwrap();
        assert_eq!(
            read_package(&dir.path().join("test-character"))
                .unwrap()
                .manifest
                .id,
            c.manifest.id
        );
        assert!(import(source.path(), dir.path(), &[c]).is_err());
    }
    #[test]
    fn rejects_unsafe_paths_and_bad_frames() {
        let mut m = manifest();
        m.sprite_sheet = "../spritesheet.png".into();
        assert!(validate(&m).is_err());
        m = manifest();
        m.id = "..".into();
        assert!(validate(&m).is_err());
        m = manifest();
        m.state_frames.insert("idle".into(), vec![8]);
        assert!(validate(&m).is_err());
        m = manifest();
        m.frame_duration = 0.0;
        assert!(validate(&m).is_err());
        m = manifest();
        m.grid.columns = usize::MAX;
        assert!(validate(&m).is_err());
    }
}
