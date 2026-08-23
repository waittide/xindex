use std::{collections::BTreeMap, fmt};

use serde::{
    Deserialize, Deserializer, Serialize, Serializer,
    de::{self, MapAccess, Visitor},
    ser::SerializeMap,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ItemKind {
    Novel,
    NovelCollection,
    Movie,
    MovieCollection,
    Show,
    ShowCollection,
    Episode,
}

impl ItemKind {
    pub const ALL: [Self; 7] = [
        Self::Novel,
        Self::NovelCollection,
        Self::Movie,
        Self::MovieCollection,
        Self::Show,
        Self::ShowCollection,
        Self::Episode,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Novel => "novel",
            Self::NovelCollection => "novel_collection",
            Self::Movie => "movie",
            Self::MovieCollection => "movie_collection",
            Self::Show => "show",
            Self::ShowCollection => "show_collection",
            Self::Episode => "episode",
        }
    }
}

impl fmt::Display for ItemKind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LinkStatus {
    #[default]
    Unknown,
    Active,
    Dead,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EpisodeType {
    #[default]
    Main,
    Special,
    Op,
    Ed,
    Pv,
    Mad,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Platform {
    pub name: String,
    pub url:  Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NovelDownload {
    #[serde(rename = "type")]
    pub download_type: String,
    pub url:           String,
    pub label:         Option<String>,
    pub format:        Option<String>,
    #[serde(default)]
    pub status:        LinkStatus,
    pub note:          Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Novel {
    pub id:        u64,
    pub title:     Title,
    #[serde(default)]
    pub nsfw:      bool,
    pub year:      Option<u16>,
    pub authors:   Vec<String>,
    #[serde(default)]
    pub platforms: Vec<Platform>,
    #[serde(default)]
    pub summary:   Option<Title>,
    #[serde(default)]
    pub downloads: Vec<NovelDownload>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OriginalTitle {
    pub text:     String,
    pub language: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Translation {
    pub text:     String,
    pub language: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Title {
    pub original:     OriginalTitle,
    #[serde(default)]
    pub translations: Vec<Translation>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MetadataSource {
    pub provider: String,
    pub id:       String,
    pub url:      Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MediaDownload {
    #[serde(rename = "type")]
    pub download_type:      String,
    pub url:                String,
    pub label:              Option<String>,
    #[serde(default)]
    pub status:             LinkStatus,
    #[serde(default)]
    pub audio_languages:    Vec<String>,
    #[serde(default)]
    pub subtitle_languages: Vec<String>,
    pub note:               Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Images {
    pub large:  Option<String>,
    pub common: Option<String>,
    pub medium: Option<String>,
    pub small:  Option<String>,
    pub grid:   Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Movie {
    pub id:               u64,
    pub title:            Title,
    #[serde(default)]
    pub nsfw:             bool,
    pub year:             Option<u16>,
    #[serde(default)]
    pub languages:        Vec<String>,
    #[serde(default)]
    pub platform:         Option<String>,
    #[serde(default)]
    pub date:             Option<String>,
    #[serde(default)]
    pub summary:          Option<Title>,
    #[serde(default)]
    pub images:           Option<Images>,
    #[serde(default)]
    pub tags:             Vec<String>,
    #[serde(default)]
    pub metadata_sources: Vec<MetadataSource>,
    #[serde(default)]
    pub downloads:        Vec<MediaDownload>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Show {
    pub id:               u64,
    pub title:            Title,
    #[serde(default)]
    pub nsfw:             bool,
    pub year:             Option<u16>,
    #[serde(default)]
    pub languages:        Vec<String>,
    #[serde(default)]
    pub platform:         Option<String>,
    #[serde(default)]
    pub date:             Option<String>,
    #[serde(default)]
    pub summary:          Option<Title>,
    #[serde(default)]
    pub images:           Option<Images>,
    #[serde(default)]
    pub tags:             Vec<String>,
    #[serde(default)]
    pub metadata_sources: Vec<MetadataSource>,
    #[serde(default)]
    pub downloads:        Vec<MediaDownload>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Episode {
    pub id:      u64,
    pub show_id: u64,
    pub title:   Title,
    #[serde(default)]
    pub nsfw:    bool,
    #[serde(default, rename = "type")]
    pub episode_type: EpisodeType,
    #[serde(default)]
    pub sort:    f64,
    #[serde(default)]
    pub ep:      u32,
    #[serde(default)]
    pub airdate: Option<String>,
    #[serde(default)]
    pub duration: Option<u32>,
    #[serde(default)]
    pub summary: Option<Title>,
    #[serde(default)]
    pub downloads: Vec<MediaDownload>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NumberedMembers(BTreeMap<u32, Vec<u64>>);

impl NumberedMembers {
    pub fn iter(&self) -> impl Iterator<Item = (&u32, &Vec<u64>)> {
        self.0.iter()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl Serialize for NumberedMembers {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut map = serializer.serialize_map(Some(self.0.len()))?;
        for (number, ids) in &self.0 {
            map.serialize_entry(&number.to_string(), ids)?;
        }
        map.end()
    }
}

impl<'de> Deserialize<'de> for NumberedMembers {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct NumberedMembersVisitor;

        impl<'de> Visitor<'de> for NumberedMembersVisitor {
            type Value = NumberedMembers;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("以无前导零的非负整数作为键的对象")
            }

            fn visit_map<M>(self, mut access: M) -> Result<Self::Value, M::Error>
            where
                M: MapAccess<'de>,
            {
                let mut members = BTreeMap::new();
                while let Some((key, ids)) = access.next_entry::<String, Vec<u64>>()? {
                    if key.is_empty()
                        || (key.len() > 1 && key.starts_with('0'))
                        || !key.bytes().all(|byte| byte.is_ascii_digit())
                    {
                        return Err(de::Error::custom(format!("无效的集合序号 {key:?}")));
                    }
                    let number = key.parse::<u32>().map_err(de::Error::custom)?;
                    if members.insert(number, ids).is_some() {
                        return Err(de::Error::custom(format!("集合序号 {key:?} 重复")));
                    }
                }
                Ok(NumberedMembers(members))
            }
        }

        deserializer.deserialize_map(NumberedMembersVisitor)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NovelCollection {
    pub id:      u64,
    pub title:   Title,
    #[serde(default)]
    pub nsfw:    bool,
    #[serde(default)]
    pub summary: Option<Title>,
    pub volumes: NumberedMembers,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MovieCollection {
    pub id:           u64,
    pub title:        Title,
    #[serde(default)]
    pub nsfw:         bool,
    #[serde(default)]
    pub summary:      Option<Title>,
    pub installments: NumberedMembers,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShowCollection {
    pub id:      u64,
    pub title:   Title,
    #[serde(default)]
    pub nsfw:    bool,
    #[serde(default)]
    pub summary: Option<Title>,
    pub seasons: NumberedMembers,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Item {
    Novel(Novel),
    NovelCollection(NovelCollection),
    Movie(Movie),
    MovieCollection(MovieCollection),
    Show(Show),
    ShowCollection(ShowCollection),
    Episode(Episode),
}

impl Item {
    pub const fn kind(&self) -> ItemKind {
        match self {
            Self::Novel(_) => ItemKind::Novel,
            Self::NovelCollection(_) => ItemKind::NovelCollection,
            Self::Movie(_) => ItemKind::Movie,
            Self::MovieCollection(_) => ItemKind::MovieCollection,
            Self::Show(_) => ItemKind::Show,
            Self::ShowCollection(_) => ItemKind::ShowCollection,
            Self::Episode(_) => ItemKind::Episode,
        }
    }

    pub const fn id(&self) -> u64 {
        match self {
            Self::Novel(item) => item.id,
            Self::NovelCollection(item) => item.id,
            Self::Movie(item) => item.id,
            Self::MovieCollection(item) => item.id,
            Self::Show(item) => item.id,
            Self::ShowCollection(item) => item.id,
            Self::Episode(item) => item.id,
        }
    }

    pub fn year(&self) -> Option<u16> {
        match self {
            Self::Novel(item) => item.year,
            Self::Movie(item) => item.year,
            Self::Show(item) => item.year,
            Self::NovelCollection(_)
            | Self::MovieCollection(_)
            | Self::ShowCollection(_)
            | Self::Episode(_) => None,
        }
    }

    pub fn display_name(&self) -> &str {
        match self {
            Self::Novel(item) => &item.title.original.text,
            Self::NovelCollection(item) => &item.title.original.text,
            Self::Movie(item) => &item.title.original.text,
            Self::MovieCollection(item) => &item.title.original.text,
            Self::Show(item) => &item.title.original.text,
            Self::ShowCollection(item) => &item.title.original.text,
            Self::Episode(item) => &item.title.original.text,
        }
    }

    pub fn members(&self) -> Option<&NumberedMembers> {
        match self {
            Self::NovelCollection(item) => Some(&item.volumes),
            Self::MovieCollection(item) => Some(&item.installments),
            Self::ShowCollection(item) => Some(&item.seasons),
            _ => None,
        }
    }

    pub fn show_id(&self) -> Option<u64> {
        match self {
            Self::Episode(item) => Some(item.show_id),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Novel, Platform};

    #[test]
    fn missing_options_are_none_and_serialize_as_null() {
        let novel = serde_json::from_str::<Novel>(
            r#"{
                "id": 1,
                "title": {"original": {"text": "Example", "language": "zh-Hans"}, "translations": []},
                "authors": ["Author"]
            }"#,
        )
        .unwrap();
        assert_eq!(novel.year, None);
        assert_eq!(serde_json::to_value(novel).unwrap()["year"], serde_json::Value::Null);

        let platform = Platform {
            name: "Example".to_owned(),
            url:  None,
        };
        assert_eq!(serde_json::to_value(platform).unwrap()["url"], serde_json::Value::Null);
    }

    #[test]
    fn episode_type_serializes_to_lowercase_string() {
        let episode = super::Episode {
            id:        1,
            show_id:   2,
            title:     super::Title {
                original:     super::OriginalTitle {
                    text:     "Example".to_owned(),
                    language: "ja".to_owned(),
                },
                translations: vec![],
            },
            nsfw:      false,
            episode_type: super::EpisodeType::Special,
            sort:       1.5,
            ep:         0,
            airdate:    None,
            duration:   None,
            summary:    None,
            downloads:  vec![],
        };
        let value = serde_json::to_value(&episode).unwrap();
        assert_eq!(value["type"], serde_json::Value::String("special".to_owned()));
        assert_eq!(value["ep"], serde_json::Value::from(0));
        assert_eq!(value["sort"], serde_json::Value::from(1.5));
    }
}
