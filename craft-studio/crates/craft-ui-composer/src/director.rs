use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::color::Color;
use crate::error::Result;
use crate::spec::{
    Align, BubbleTail, ButtonVariant, Edges, InteractionState, ItemRarity, Justify, LabelRole,
    LayoutProps, PanelStyle, ProgressStyle, SizeSpec, SlotEmblem, TextAlign, UINode, UISpec,
};
use crate::style_dna::StyleDNA;

/// Five canonical commercial game UI screen archetypes used for design composition & acceptance benchmarking.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ScreenArchetype {
    #[default]
    Guild,
    Inventory,
    Character,
    QuestLog,
    Settings,
}

impl ScreenArchetype {
    pub const ALL: [Self; 5] = [
        Self::Guild,
        Self::Inventory,
        Self::Character,
        Self::QuestLog,
        Self::Settings,
    ];

    pub fn slug(self) -> &'static str {
        match self {
            Self::Guild => "guild",
            Self::Inventory => "inventory",
            Self::Character => "character",
            Self::QuestLog => "quest_log",
            Self::Settings => "settings",
        }
    }

    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::Guild => "宗门管理",
            Self::Inventory => "背包物品",
            Self::Character => "角色属性",
            Self::QuestLog => "任务日志",
            Self::Settings => "系统设置",
        }
    }

    pub fn from_name(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "guild" | "sect" | "宗门" | "仙盟" => Some(Self::Guild),
            "inventory" | "bag" | "背包" | "物品" => Some(Self::Inventory),
            "character" | "hero" | "role" | "角色" | "属性" => Some(Self::Character),
            "quest" | "quest_log" | "questlog" | "任务" | "委托" => Some(Self::QuestLog),
            "settings" | "setting" | "config" | "设置" => Some(Self::Settings),
            _ => None,
        }
    }
}

/// Semantic emphasis for an action button in a `UIBrief` (enforces <= 1 Primary CTA per screen).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ActionEmphasis {
    #[default]
    Primary,
    Secondary,
    Destructive,
    Ghost,
}

impl From<ActionEmphasis> for ButtonVariant {
    fn from(e: ActionEmphasis) -> Self {
        match e {
            ActionEmphasis::Primary => ButtonVariant::Primary,
            ActionEmphasis::Secondary => ButtonVariant::Secondary,
            ActionEmphasis::Destructive => ButtonVariant::Danger,
            ActionEmphasis::Ghost => ButtonVariant::Ghost,
        }
    }
}

/// Semantic hero spotlight description (character, guild sanctum, or featured artifact).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HeroBrief {
    pub name: String,
    #[serde(default)]
    pub subtitle: Option<String>,
    #[serde(default)]
    pub level_badge: Option<String>,
    #[serde(default)]
    pub power_text: Option<String>,
    #[serde(default)]
    pub stars: u8,
    #[serde(default)]
    pub max_stars: u8,
    #[serde(default)]
    pub emblem: SlotEmblem,
    #[serde(default)]
    pub stamp_key: Option<String>,
}

/// Semantic item entry for Inventory, Guild Treasury, Equipment, or Quest Rewards.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ItemBrief {
    pub name: String,
    #[serde(default)]
    pub rarity: ItemRarity,
    #[serde(default)]
    pub count: Option<String>,
    #[serde(default)]
    pub emblem: SlotEmblem,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub stats: Vec<String>,
    #[serde(default)]
    pub selected: bool,
    #[serde(default)]
    pub stamp_key: Option<String>,
}

/// Semantic numeric gauge / attribute bar.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StatBrief {
    pub label: String,
    pub value: f32,
    #[serde(default)]
    pub display: Option<String>,
    #[serde(default)]
    pub style: ProgressStyle,
    #[serde(default)]
    pub segments: Option<u32>,
}

/// Semantic quest or mission entry for QuestLog / Guild bounties.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuestBrief {
    pub title: String,
    #[serde(default)]
    pub difficulty: String,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub objective: String,
    #[serde(default)]
    pub progress: f32,
    #[serde(default)]
    pub progress_text: String,
    #[serde(default)]
    pub selected: bool,
    #[serde(default)]
    pub emblem: SlotEmblem,
}

/// Semantic control variant inside a Settings screen.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SettingControl {
    Toggle {
        checked: bool,
    },
    Slider {
        value: f32,
        #[serde(default)]
        display: Option<String>,
    },
}

/// Single semantic setting preference row.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SettingBrief {
    pub group: String,
    pub label: String,
    #[serde(default)]
    pub description: Option<String>,
    pub control: SettingControl,
}

/// Semantic user action button.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActionBrief {
    pub label: String,
    #[serde(default)]
    pub emphasis: ActionEmphasis,
}

/// Pure semantic Game UI Design Brief — zero pixel coordinates, zero hex colors.
///
/// The AI Design Director compiles a single `UIBrief` into 3 genuinely distinct layout candidates
/// with automatic visual-weight attenuation (`HeroFrame` -> `SectionCard` -> `SubtleSurface`)
/// and enforces aesthetic rules (single Primary CTA, focal center, whitespace rhythm).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UIBrief {
    #[serde(default)]
    pub archetype: ScreenArchetype,
    pub title: String,
    #[serde(default)]
    pub subtitle: Option<String>,
    #[serde(default)]
    pub tabs: Vec<String>,
    #[serde(default)]
    pub active_tab: usize,
    #[serde(default)]
    pub tab_dots: Vec<usize>,
    #[serde(default)]
    pub hero: Option<HeroBrief>,
    #[serde(default)]
    pub items: Vec<ItemBrief>,
    #[serde(default)]
    pub stats: Vec<StatBrief>,
    #[serde(default)]
    pub traits: Vec<String>,
    #[serde(default)]
    pub quests: Vec<QuestBrief>,
    #[serde(default)]
    pub settings: Vec<SettingBrief>,
    #[serde(default)]
    pub actions: Vec<ActionBrief>,
    #[serde(default)]
    pub footer_hint: Option<String>,
    #[serde(default)]
    pub canvas_width: Option<u32>,
    #[serde(default)]
    pub canvas_height: Option<u32>,
}

impl UIBrief {
    pub fn from_json_file(path: &Path) -> Result<Self> {
        let raw = std::fs::read_to_string(path)?;
        Ok(serde_json::from_str(&raw)?)
    }

    pub fn from_json_str(json: &str) -> Result<Self> {
        Ok(serde_json::from_str(json)?)
    }

    pub fn to_json_pretty(&self) -> Result<String> {
        Ok(serde_json::to_string_pretty(self)?)
    }
}

/// One structurally distinct layout candidate generated from a `UIBrief`.
#[derive(Debug, Clone)]
pub struct LayoutCandidate {
    pub variant_index: usize,
    pub strategy_id: &'static str,
    pub strategy_name_zh: &'static str,
    pub rationale: String,
    pub spec: UISpec,
}

/// Generate a rich, authentic Chinese game UI brief for any of the 5 canonical screen archetypes.
pub fn canonical_brief(archetype: ScreenArchetype) -> UIBrief {
    match archetype {
        ScreenArchetype::Guild => UIBrief {
            archetype: ScreenArchetype::Guild,
            title: "仙盟灵殿 · 纵横四海".to_owned(),
            subtitle: Some("盟主：青云子  ·  在线 28/40  ·  灵气充盈".to_owned()),
            tabs: vec![
                "灵殿总览".to_owned(),
                "炼丹秘境".to_owned(),
                "仙盟宝库".to_owned(),
                "道友名册".to_owned(),
            ],
            active_tab: 0,
            tab_dots: vec![1, 2],
            hero: Some(HeroBrief {
                name: "纵横四海 · 四阶仙盟".to_owned(),
                subtitle: Some("护山灵脉已觉醒 · 每日修炼双倍贡献".to_owned()),
                level_badge: Some("筑基圆满".to_owned()),
                power_text: Some("仙盟战力 186,400".to_owned()),
                stars: 4,
                max_stars: 5,
                emblem: SlotEmblem::SpiritLotus,
                stamp_key: None,
            }),
            items: vec![
                ItemBrief {
                    name: "聚灵丹".to_owned(),
                    rarity: ItemRarity::Common,
                    count: Some("x12".to_owned()),
                    emblem: SlotEmblem::ElixirGourd,
                    description: Some("凝聚天地灵气，提升宗门修炼速度 +15%。".to_owned()),
                    stats: vec!["修炼增速 +15%".to_owned()],
                    selected: false,
                    stamp_key: None,
                },
                ItemBrief {
                    name: "御风符".to_owned(),
                    rarity: ItemRarity::Rare,
                    count: Some("+6".to_owned()),
                    emblem: SlotEmblem::Talisman,
                    description: Some("太虚道篆符箓，宗门秘境探索提速。".to_owned()),
                    stats: vec!["历练速度 +25%".to_owned()],
                    selected: false,
                    stamp_key: None,
                },
                ItemBrief {
                    name: "青莲剑".to_owned(),
                    rarity: ItemRarity::Epic,
                    count: Some("九品".to_owned()),
                    emblem: SlotEmblem::JadeSword,
                    description: Some("青莲灵玉所铸飞剑，镇守护山大阵核心。".to_owned()),
                    stats: vec!["大阵威能 +420".to_owned()],
                    selected: true,
                    stamp_key: None,
                },
                ItemBrief {
                    name: "九转金丹".to_owned(),
                    rarity: ItemRarity::Legendary,
                    count: Some("满阶".to_owned()),
                    emblem: SlotEmblem::SpiritLotus,
                    description: Some("上古炼丹至宝，全盟突破概率大幅提升。".to_owned()),
                    stats: vec!["突破几率 +30%".to_owned()],
                    selected: false,
                    stamp_key: None,
                },
            ],
            stats: vec![
                StatBrief {
                    label: "护山大阵 · 气血结界".to_owned(),
                    value: 0.86,
                    display: Some("结界  2,580 / 3,000".to_owned()),
                    style: ProgressStyle::Health,
                    segments: Some(10),
                },
                StatBrief {
                    label: "聚灵阵眼 · 灵气充盈".to_owned(),
                    value: 0.72,
                    display: Some("灵气  720 / 1,000".to_owned()),
                    style: ProgressStyle::Mana,
                    segments: Some(8),
                },
                StatBrief {
                    label: "仙盟修为 · 开辟进度".to_owned(),
                    value: 0.78,
                    display: Some("598 / 766".to_owned()),
                    style: ProgressStyle::Xp,
                    segments: None,
                },
            ],
            traits: vec![
                "· 护山灵脉加成：全盟成员灵力上限 +12%".to_owned(),
                "· 今日灵泉已开启：修炼可额外获赠九转金丹碎片".to_owned(),
            ],
            quests: vec![],
            settings: vec![],
            actions: vec![
                ActionBrief {
                    label: "仙盟日志".to_owned(),
                    emphasis: ActionEmphasis::Ghost,
                },
                ActionBrief {
                    label: "一键捐献".to_owned(),
                    emphasis: ActionEmphasis::Secondary,
                },
                ActionBrief {
                    label: "前往修炼".to_owned(),
                    emphasis: ActionEmphasis::Primary,
                },
            ],
            footer_hint: Some("提示：灵脉已圆满，今日前往修炼可领取双倍仙盟贡献。".to_owned()),
            canvas_width: Some(980),
            canvas_height: Some(720),
        },
        ScreenArchetype::Inventory => UIBrief {
            archetype: ScreenArchetype::Inventory,
            title: "乾坤灵囊 · 仙品宝库".to_owned(),
            subtitle: Some("灵石 85,840  ·  灵玉 2,746  ·  容量 36 / 60".to_owned()),
            tabs: vec![
                "全部宝物".to_owned(),
                "神兵法宝".to_owned(),
                "灵丹妙药".to_owned(),
                "奇珍材料".to_owned(),
            ],
            active_tab: 1,
            tab_dots: vec![2],
            hero: Some(HeroBrief {
                name: "青莲破云剑".to_owned(),
                subtitle: Some("九品仙器 · 剑修本命法宝".to_owned()),
                level_badge: Some("Lv.23".to_owned()),
                power_text: Some("灵纹攻击 +5,020".to_owned()),
                stars: 4,
                max_stars: 5,
                emblem: SlotEmblem::JadeSword,
                stamp_key: None,
            }),
            items: vec![
                ItemBrief {
                    name: "青莲破云剑".to_owned(),
                    rarity: ItemRarity::Legendary,
                    count: Some("Lv.23".to_owned()),
                    emblem: SlotEmblem::JadeSword,
                    description: Some("每回合结束对敌方灵力最高单位释放一道青莲剑气。".to_owned()),
                    stats: vec![
                        "灵纹攻击：5,020 (+20%)".to_owned(),
                        "会心一击：+18.5%  ·  破甲 +12%".to_owned(),
                    ],
                    selected: true,
                    stamp_key: None,
                },
                ItemBrief {
                    name: "九转金丹".to_owned(),
                    rarity: ItemRarity::Legendary,
                    count: Some("x6".to_owned()),
                    emblem: SlotEmblem::SpiritLotus,
                    description: None,
                    stats: vec![],
                    selected: false,
                    stamp_key: None,
                },
                ItemBrief {
                    name: "玄玉护心镜".to_owned(),
                    rarity: ItemRarity::Epic,
                    count: Some("+9".to_owned()),
                    emblem: SlotEmblem::Shield,
                    description: None,
                    stats: vec![],
                    selected: false,
                    stamp_key: None,
                },
                ItemBrief {
                    name: "太虚冰晶".to_owned(),
                    rarity: ItemRarity::Epic,
                    count: Some("x18".to_owned()),
                    emblem: SlotEmblem::Crystal,
                    description: None,
                    stats: vec![],
                    selected: false,
                    stamp_key: None,
                },
                ItemBrief {
                    name: "御风道符".to_owned(),
                    rarity: ItemRarity::Rare,
                    count: Some("x24".to_owned()),
                    emblem: SlotEmblem::Talisman,
                    description: None,
                    stats: vec![],
                    selected: false,
                    stamp_key: None,
                },
                ItemBrief {
                    name: "聚灵玉露".to_owned(),
                    rarity: ItemRarity::Rare,
                    count: Some("x12".to_owned()),
                    emblem: SlotEmblem::ElixirGourd,
                    description: None,
                    stats: vec![],
                    selected: false,
                    stamp_key: None,
                },
                ItemBrief {
                    name: "星辰灵核".to_owned(),
                    rarity: ItemRarity::Epic,
                    count: Some("x4".to_owned()),
                    emblem: SlotEmblem::Core,
                    description: None,
                    stats: vec![],
                    selected: false,
                    stamp_key: None,
                },
                ItemBrief {
                    name: "回春灵液".to_owned(),
                    rarity: ItemRarity::Common,
                    count: Some("x35".to_owned()),
                    emblem: SlotEmblem::Potion,
                    description: None,
                    stats: vec![],
                    selected: false,
                    stamp_key: None,
                },
                ItemBrief {
                    name: "引星石".to_owned(),
                    rarity: ItemRarity::Rare,
                    count: Some("x9".to_owned()),
                    emblem: SlotEmblem::Star,
                    description: None,
                    stats: vec![],
                    selected: false,
                    stamp_key: None,
                },
            ],
            stats: vec![StatBrief {
                label: "法宝契合度 · 剑意圆满".to_owned(),
                value: 0.84,
                display: Some("契合  840 / 1,000".to_owned()),
                style: ProgressStyle::Energy,
                segments: Some(8),
            }],
            traits: vec![
                "【青莲剑雨】每回合回复己方气血最低道友 200% 攻击生命".to_owned(),
                "【剑意共鸣】装备同源玉佩时，暴击伤害额外 +15%".to_owned(),
            ],
            quests: vec![],
            settings: vec![],
            actions: vec![
                ActionBrief {
                    label: "一键整理".to_owned(),
                    emphasis: ActionEmphasis::Ghost,
                },
                ActionBrief {
                    label: "灵炼强化".to_owned(),
                    emphasis: ActionEmphasis::Secondary,
                },
                ActionBrief {
                    label: "装备法宝".to_owned(),
                    emphasis: ActionEmphasis::Primary,
                },
            ],
            footer_hint: Some("双击法宝格可快速穿戴或卸下，批量分解可回收玄铁灵砂。".to_owned()),
            canvas_width: Some(980),
            canvas_height: Some(720),
        },
        ScreenArchetype::Character => UIBrief {
            archetype: ScreenArchetype::Character,
            title: "道友仙途 · 青云剑尊".to_owned(),
            subtitle: Some("青云宗掌门弟子 · 金丹后期 · 灵根：天品木灵".to_owned()),
            tabs: vec![
                "属性境界".to_owned(),
                "本命神兵".to_owned(),
                "功法秘籍".to_owned(),
                "仙途生平".to_owned(),
            ],
            active_tab: 0,
            tab_dots: vec![2],
            hero: Some(HeroBrief {
                name: "青云子 · 剑心通明".to_owned(),
                subtitle: Some("物理免伤 +8%  ·  青莲剑意领悟中".to_owned()),
                level_badge: Some("金丹九层".to_owned()),
                power_text: Some("战力 1,234,567".to_owned()),
                stars: 5,
                max_stars: 5,
                emblem: SlotEmblem::JadeSword,
                stamp_key: None,
            }),
            items: vec![
                ItemBrief {
                    name: "青莲剑".to_owned(),
                    rarity: ItemRarity::Legendary,
                    count: Some("+12".to_owned()),
                    emblem: SlotEmblem::JadeSword,
                    description: None,
                    stats: vec![],
                    selected: false,
                    stamp_key: None,
                },
                ItemBrief {
                    name: "玄武甲".to_owned(),
                    rarity: ItemRarity::Epic,
                    count: Some("+9".to_owned()),
                    emblem: SlotEmblem::Shield,
                    description: None,
                    stats: vec![],
                    selected: false,
                    stamp_key: None,
                },
                ItemBrief {
                    name: "聚灵佩".to_owned(),
                    rarity: ItemRarity::Rare,
                    count: Some("+8".to_owned()),
                    emblem: SlotEmblem::Crystal,
                    description: None,
                    stats: vec![],
                    selected: false,
                    stamp_key: None,
                },
                ItemBrief {
                    name: "神行符".to_owned(),
                    rarity: ItemRarity::Epic,
                    count: Some("+10".to_owned()),
                    emblem: SlotEmblem::Talisman,
                    description: None,
                    stats: vec![],
                    selected: false,
                    stamp_key: None,
                },
            ],
            stats: vec![
                StatBrief {
                    label: "气血丹田 · 肉身强度".to_owned(),
                    value: 0.91,
                    display: Some("气血  91,780 / 100,000".to_owned()),
                    style: ProgressStyle::Health,
                    segments: Some(10),
                },
                StatBrief {
                    label: "灵海真元 · 术法威能".to_owned(),
                    value: 0.78,
                    display: Some("灵力  15,600 / 20,000".to_owned()),
                    style: ProgressStyle::Mana,
                    segments: Some(8),
                },
                StatBrief {
                    label: "渡劫修为 · 距离元婴境".to_owned(),
                    value: 0.88,
                    display: Some("修为  8,800 / 10,000".to_owned()),
                    style: ProgressStyle::Xp,
                    segments: None,
                },
            ],
            traits: vec![
                "攻击 9,178   ·   物防 4,260   ·   法防 3,980   ·   暴伤 185%".to_owned(),
                "【天赋 · 先祖之佑】气血低于 25% 时立刻恢复 25% 气血并获得护盾".to_owned(),
            ],
            quests: vec![],
            settings: vec![],
            actions: vec![
                ActionBrief {
                    label: "洗髓重修".to_owned(),
                    emphasis: ActionEmphasis::Ghost,
                },
                ActionBrief {
                    label: "丹药淬体".to_owned(),
                    emphasis: ActionEmphasis::Secondary,
                },
                ActionBrief {
                    label: "突破元婴".to_owned(),
                    emphasis: ActionEmphasis::Primary,
                },
            ],
            footer_hint: Some("元婴雷劫准备度已达 88%，服下九转金丹后即可稳妥渡劫。".to_owned()),
            canvas_width: Some(980),
            canvas_height: Some(720),
        },
        ScreenArchetype::QuestLog => UIBrief {
            archetype: ScreenArchetype::QuestLog,
            title: "悬赏委托 · 宗门历练".to_owned(),
            subtitle: Some("当前可接取 4 项历练  ·  今日已完成 3 / 5".to_owned()),
            tabs: vec![
                "全部委托".to_owned(),
                "主线仙途".to_owned(),
                "宗门悬赏".to_owned(),
                "秘境奇遇".to_owned(),
            ],
            active_tab: 1,
            tab_dots: vec![2],
            hero: None,
            items: vec![
                ItemBrief {
                    name: "聚灵丹".to_owned(),
                    rarity: ItemRarity::Rare,
                    count: Some("x16".to_owned()),
                    emblem: SlotEmblem::ElixirGourd,
                    description: None,
                    stats: vec![],
                    selected: false,
                    stamp_key: None,
                },
                ItemBrief {
                    name: "太虚玉简".to_owned(),
                    rarity: ItemRarity::Epic,
                    count: Some("x2".to_owned()),
                    emblem: SlotEmblem::Talisman,
                    description: None,
                    stats: vec![],
                    selected: false,
                    stamp_key: None,
                },
                ItemBrief {
                    name: "九转金丹".to_owned(),
                    rarity: ItemRarity::Legendary,
                    count: Some("x1".to_owned()),
                    emblem: SlotEmblem::SpiritLotus,
                    description: None,
                    stats: vec![],
                    selected: false,
                    stamp_key: None,
                },
            ],
            stats: vec![StatBrief {
                label: "委托进度 · 肃清墨矩矿山妖气".to_owned(),
                value: 0.75,
                display: Some("已净化灵脉  3 / 4".to_owned()),
                style: ProgressStyle::Energy,
                segments: Some(4),
            }],
            traits: vec![
                "推荐条件：道友境界达到金丹五层 · 战力达到 120,000".to_owned(),
                "委托详述：九州策动，侠客远行。皇城司近期在墨矩矿山察觉异动，急需同道前往探查。".to_owned(),
            ],
            quests: vec![
                QuestBrief {
                    title: "墨矩矿山 · 暗厉诡影".to_owned(),
                    difficulty: "困难".to_owned(),
                    summary: "主线 · 探查矿脉深处的上古封印异动".to_owned(),
                    objective: "净化四处灵脉阵眼并击败矿脉妖王".to_owned(),
                    progress: 0.75,
                    progress_text: "3 / 4".to_owned(),
                    selected: true,
                    emblem: SlotEmblem::JadeSword,
                },
                QuestBrief {
                    title: "百草谷 · 采集灵露".to_owned(),
                    difficulty: "普通".to_owned(),
                    summary: "宗门 · 为炼丹房采集清晨凝结的碧玉灵露".to_owned(),
                    objective: "收集 10 份碧玉灵露".to_owned(),
                    progress: 1.0,
                    progress_text: "可领取".to_owned(),
                    selected: false,
                    emblem: SlotEmblem::ElixirGourd,
                },
                QuestBrief {
                    title: "听涛崖 · 论剑切磋".to_owned(),
                    difficulty: "简单".to_owned(),
                    summary: "奇遇 · 与剑阁长老切磋剑意感悟御剑术".to_owned(),
                    objective: "切磋胜利 1 场".to_owned(),
                    progress: 0.4,
                    progress_text: "进行中".to_owned(),
                    selected: false,
                    emblem: SlotEmblem::Talisman,
                },
                QuestBrief {
                    title: "星海遗迹 · 封印残卷".to_owned(),
                    difficulty: "困难".to_owned(),
                    summary: "奇遇 · 寻回散落在星海秘境的三页古阵残卷".to_owned(),
                    objective: "收集上古阵图残卷".to_owned(),
                    progress: 0.33,
                    progress_text: "1 / 3".to_owned(),
                    selected: false,
                    emblem: SlotEmblem::Crystal,
                },
            ],
            settings: vec![],
            actions: vec![
                ActionBrief {
                    label: "放弃委托".to_owned(),
                    emphasis: ActionEmphasis::Ghost,
                },
                ActionBrief {
                    label: "领取赏赐".to_owned(),
                    emphasis: ActionEmphasis::Secondary,
                },
                ActionBrief {
                    label: "立即出战".to_owned(),
                    emphasis: ActionEmphasis::Primary,
                },
            ],
            footer_hint: Some("完成每日全部 5 项宗门委托可额外解锁【天道秘匣】奖励。".to_owned()),
            canvas_width: Some(980),
            canvas_height: Some(720),
        },
        ScreenArchetype::Settings => UIBrief {
            archetype: ScreenArchetype::Settings,
            title: "仙府设置 · 系统偏好".to_owned(),
            subtitle: Some("当前档位：高帧率国风画质 · 自动云端同步已开启".to_owned()),
            tabs: vec![
                "画面与音画".to_owned(),
                "操作习惯".to_owned(),
                "消息推送".to_owned(),
                "账号安全".to_owned(),
            ],
            active_tab: 0,
            tab_dots: vec![],
            hero: None,
            items: vec![],
            stats: vec![],
            traits: vec![],
            quests: vec![],
            settings: vec![
                SettingBrief {
                    group: "音画调节".to_owned(),
                    label: "背景仙乐音量".to_owned(),
                    description: None,
                    control: SettingControl::Slider {
                        value: 0.78,
                        display: Some("78%".to_owned()),
                    },
                },
                SettingBrief {
                    group: "音画调节".to_owned(),
                    label: "战斗与技能音效".to_owned(),
                    description: None,
                    control: SettingControl::Slider {
                        value: 0.85,
                        display: Some("85%".to_owned()),
                    },
                },
                SettingBrief {
                    group: "音画调节".to_owned(),
                    label: "界面渲染清晰度".to_owned(),
                    description: None,
                    control: SettingControl::Slider {
                        value: 0.92,
                        display: Some("极清".to_owned()),
                    },
                },
                SettingBrief {
                    group: "体验开关".to_owned(),
                    label: "水墨粒子与灵气光效".to_owned(),
                    description: Some("开启后战斗与渡劫将展示完整国风粒子特效".to_owned()),
                    control: SettingControl::Toggle { checked: true },
                },
                SettingBrief {
                    group: "体验开关".to_owned(),
                    label: "秘境自动拾取灵宝".to_owned(),
                    description: Some("自动收录紫色及以上品质仙材与灵丹".to_owned()),
                    control: SettingControl::Toggle { checked: true },
                },
                SettingBrief {
                    group: "体验开关".to_owned(),
                    label: "宗门活动与红包提醒".to_owned(),
                    description: Some("宗门灵泉或盟战开启前 5 分钟发送轻提示".to_owned()),
                    control: SettingControl::Toggle { checked: true },
                },
                SettingBrief {
                    group: "体验开关".to_owned(),
                    label: "省电护眼柔光模式".to_owned(),
                    description: Some("降低长时间挂机时的屏幕亮度与动态刷新率".to_owned()),
                    control: SettingControl::Toggle { checked: false },
                },
            ],
            actions: vec![
                ActionBrief {
                    label: "恢复默认".to_owned(),
                    emphasis: ActionEmphasis::Secondary,
                },
                ActionBrief {
                    label: "保存设置".to_owned(),
                    emphasis: ActionEmphasis::Primary,
                },
            ],
            footer_hint: Some("所有音画与操作设置会自动同步至您的云端仙籍档案。".to_owned()),
            canvas_width: Some(980),
            canvas_height: Some(720),
        },
    }
}

/// Convenience helper: compose one screen candidate (`variant_index` in `0..=2`) for an archetype + style.
pub fn compose_screen(
    archetype: ScreenArchetype,
    style: &StyleDNA,
    variant_index: usize,
) -> UISpec {
    let brief = canonical_brief(archetype);
    let candidates = compose_candidates(&brief, style);
    let idx = variant_index.min(candidates.len().saturating_sub(1));
    candidates
        .into_iter()
        .nth(idx)
        .map(|c| c.spec)
        .unwrap_or_else(|| crate::presets::sample_dialog_spec(style))
}

/// Compile a semantic `UIBrief` into **3 structurally distinct commercial layout candidates**:
/// - Variant 0 (`主视觉聚焦构图`): Highlights a dedicated Hero focal stage / spotlight card with calm supporting content.
/// - Variant 1 (`双栏交互构图`): Balanced commercial asymmetric split tailored to the screen's primary task.
/// - Variant 2 (`顶栏仪表盘构图`): Wide hero summary banner across the top with clean structured lower deck.
pub fn compose_candidates(brief: &UIBrief, style: &StyleDNA) -> Vec<LayoutCandidate> {
    let c0 = build_candidate(brief, style, 0);
    let c1 = build_candidate(brief, style, 1);
    let c2 = build_candidate(brief, style, 2);
    vec![c0, c1, c2]
}

fn backdrop_for_style(style: &StyleDNA) -> Color {
    let lower = style.name.to_ascii_lowercase();
    if lower.contains("xianxia") {
        Color::rgb(176, 198, 178)
    } else if lower.contains("wuxia") || lower.contains("ink") {
        Color::rgb(206, 202, 192)
    } else if lower.contains("cartoon") {
        Color::rgb(198, 206, 236)
    } else if style.is_light_theme() {
        style.palette.bg_secondary.darken(0.10)
    } else {
        style.palette.bg_secondary.darken(0.28)
    }
}

fn build_footer_bar(brief: &UIBrief) -> UINode {
    // Enforce aesthetic invariant: AT MOST 1 Primary CTA button per screen!
    let mut primary_used = false;
    let mut buttons = Vec::new();
    for (idx, act) in brief.actions.iter().enumerate() {
        let variant = match act.emphasis {
            ActionEmphasis::Primary => {
                if primary_used {
                    ButtonVariant::Secondary
                } else {
                    primary_used = true;
                    ButtonVariant::Primary
                }
            }
            other => ButtonVariant::from(other),
        };
        let btn_w = if variant == ButtonVariant::Primary {
            188.0
        } else {
            148.0
        };
        buttons.push(UINode::Button { skin: None, visible_label: None,
            id: format!("footer_btn_{idx}"),
            label: act.label.clone(),
            variant,
            state: InteractionState::Normal,
            widget_state: None,
            contour: None,
            surface_edge: None,
            text_align: None,
            layout: LayoutProps {
                width: SizeSpec::Fixed(btn_w),
                height: SizeSpec::Fixed(48.0),
                ..LayoutProps::default()
            },
        });
    }

    UINode::Row {
        id: "footer_actions".to_owned(),
        skin: None,
        layout: LayoutProps {
            width: SizeSpec::Fill,
            height: SizeSpec::Fixed(50.0),
            gap: 14.0,
            align: Align::Center,
            justify: Justify::End,
            ..LayoutProps::default()
        },
        children: buttons,
    }
}

fn wrap_root_shell(brief: &UIBrief, style: &StyleDNA, body_children: Vec<UINode>) -> UISpec {
    let w = brief.canvas_width.unwrap_or(980);
    let h = brief.canvas_height.unwrap_or(720);
    let mut panel_children = Vec::new();

    if !brief.tabs.is_empty() {
        panel_children.push(UINode::TabBar {
            id: "main_tabs".to_owned(),
            tabs: brief.tabs.clone(),
            active_index: brief.active_tab.min(brief.tabs.len().saturating_sub(1)),
            notification_dots: brief.tab_dots.clone(),
            layout: LayoutProps {
                width: SizeSpec::Fill,
                height: SizeSpec::Fixed(40.0),
                ..LayoutProps::default()
            },
        });
    }

    panel_children.extend(body_children);

    if let Some(ref hint) = brief.footer_hint {
        panel_children.push(UINode::Label {
            id: "footer_hint".to_owned(),
            text: hint.clone(),
            role: LabelRole::Caption,
            align: TextAlign::Left,
            color_override: None,
            layout: LayoutProps {
                width: SizeSpec::Fill,
                height: SizeSpec::Fixed(18.0),
                ..LayoutProps::default()
            },
        });
    }

    if !brief.actions.is_empty() {
        panel_children.push(build_footer_bar(brief));
    }

    UISpec {
        canvas_width: w,
        canvas_height: h,
        backdrop_color: Some(backdrop_for_style(style)),
        backdrop_vignette: true,
        root: UINode::Column {
            id: "screen_margin".to_owned(),
            layout: LayoutProps {
                width: SizeSpec::Fill,
                height: SizeSpec::Fill,
                padding: Edges::new(50.0, 42.0, 28.0, 42.0),
                align: Align::Stretch,
                justify: Justify::Center,
                ..LayoutProps::default()
            },
            children: vec![UINode::Panel {
                id: "main_dialog".to_owned(),
                title: Some(brief.title.clone()),
                panel_style: PanelStyle::Elevated,
                nine_slice: false,
                close_button: None,
                skin: None,
                bubble_tail: BubbleTail::None,
                layout: LayoutProps {
                    width: SizeSpec::Fill,
                    height: SizeSpec::Fill,
                    padding: Edges::new(8.0, 22.0, 16.0, 22.0),
                    gap: 12.0,
                    align: Align::Stretch,
                    ..LayoutProps::default()
                },
                children: panel_children,
            }],
        },
    }
}

fn build_candidate(brief: &UIBrief, style: &StyleDNA, variant: usize) -> LayoutCandidate {
    match brief.archetype {
        ScreenArchetype::Guild => compose_guild(brief, style, variant),
        ScreenArchetype::Inventory => compose_inventory(brief, style, variant),
        ScreenArchetype::Character => compose_character(brief, style, variant),
        ScreenArchetype::QuestLog => compose_quest_log(brief, style, variant),
        ScreenArchetype::Settings => compose_settings(brief, style, variant),
    }
}

fn make_item_slot(idx: usize, item: &ItemBrief, size: f32) -> UINode {
    UINode::IconSlot { skin: None,
        id: format!("item_slot_{idx}"),
        rarity: item.rarity,
        badge: item.count.clone(),
        emblem: item.emblem,
        label: Some(item.name.clone()),
        stamp_key: item.stamp_key.clone(),
        frame_style: crate::spec::SlotFrameStyle::default(),
        alert_dot: false,
        contour: None,
        surface_edge: None,
        interaction_state: crate::craft_primitives::WidgetInteractionState::Default,
        layout: LayoutProps {
            width: SizeSpec::Fixed(size),
            height: SizeSpec::Fixed(size + 14.0),
            ..LayoutProps::default()
        },
    }
}

fn make_stat_bars(stats: &[StatBrief], prefix: &str) -> Vec<UINode> {
    let mut out = Vec::new();
    for (i, st) in stats.iter().enumerate() {
        out.push(UINode::Label {
            id: format!("{prefix}_lbl_{i}"),
            text: st.label.clone(),
            role: LabelRole::Caption,
            align: TextAlign::Left,
            color_override: None,
            layout: LayoutProps {
                width: SizeSpec::Fill,
                height: SizeSpec::Fixed(18.0),
                ..LayoutProps::default()
            },
        });
        out.push(UINode::ProgressBar {
            id: format!("{prefix}_bar_{i}"),
            value: st.value,
            label: st.display.clone(),
            fill_style: st.style,
            segments: st.segments,
            layout: LayoutProps {
                width: SizeSpec::Fill,
                height: SizeSpec::Fixed(28.0),
                ..LayoutProps::default()
            },
        });
    }
    out
}

fn make_hero_stage_node(hero: &HeroBrief, width: SizeSpec, height: SizeSpec) -> UINode {
    UINode::HeroStage {
        id: "hero_focal_stage".to_owned(),
        title: hero.name.clone(),
        subtitle: hero.subtitle.clone(),
        level_badge: hero.level_badge.clone(),
        stars: hero.stars,
        max_stars: hero.max_stars,
        emblem: hero.emblem,
        power_text: hero.power_text.clone(),
        stamp_key: hero.stamp_key.clone(),
        layout: LayoutProps {
            width,
            height,
            ..LayoutProps::default()
        },
    }
}

fn compose_guild(brief: &UIBrief, style: &StyleDNA, variant: usize) -> LayoutCandidate {
    let hero = brief.hero.clone().unwrap_or(HeroBrief {
        name: brief.title.clone(),
        subtitle: brief.subtitle.clone(),
        level_badge: Some("四阶".to_owned()),
        power_text: Some("仙盟战力 186,400".to_owned()),
        stars: 4,
        max_stars: 5,
        emblem: SlotEmblem::SpiritLotus,
        stamp_key: None,
    });

    match variant {
        0 => {
            // Variant 0: Left Hero Focal Stage + Right calm SectionCard (metrics + horizontal treasury strip)
            let mut right_children = vec![
                UINode::Divider {
                    id: "guild_stat_hdr".to_owned(),
                    title: Some("护山灵阵状态".to_owned()),
                    layout: LayoutProps {
                        width: SizeSpec::Fill,
                        height: SizeSpec::Fixed(24.0),
                        ..LayoutProps::default()
                    },
                },
            ];
            right_children.extend(make_stat_bars(&brief.stats, "guild"));
            right_children.push(UINode::Divider {
                id: "guild_vault_hdr".to_owned(),
                title: Some("宗门灵宝".to_owned()),
                layout: LayoutProps {
                    width: SizeSpec::Fill,
                    height: SizeSpec::Fixed(24.0),
                    ..LayoutProps::default()
                },
            });
            let row_items = brief
                .items
                .iter()
                .take(4)
                .enumerate()
                .map(|(i, it)| make_item_slot(i, it, 88.0))
                .collect();
            right_children.push(UINode::Row {
                id: "guild_treasury_strip".to_owned(),
                skin: None,
                layout: LayoutProps {
                    width: SizeSpec::Fill,
                    height: SizeSpec::Fixed(106.0),
                    gap: 14.0,
                    align: Align::Center,
                    justify: Justify::SpaceBetween,
                    ..LayoutProps::default()
                },
                children: row_items,
            });

            let body = vec![UINode::Row {
                id: "guild_spotlight_split".to_owned(),
                skin: None,
                layout: LayoutProps {
                    width: SizeSpec::Fill,
                    height: SizeSpec::Fill,
                    gap: 18.0,
                    align: Align::Stretch,
                    ..LayoutProps::default()
                },
                children: vec![
                    make_hero_stage_node(&hero, SizeSpec::Fixed(290.0), SizeSpec::Fill),
                    UINode::Panel {
                        id: "guild_detail_card".to_owned(),
                        title: None,
                        panel_style: PanelStyle::SectionCard,
                        nine_slice: true,
                        close_button: Some(false),
                        skin: None,
                        bubble_tail: BubbleTail::None,
                        layout: LayoutProps {
                            width: SizeSpec::Fill,
                            height: SizeSpec::Fill,
                            padding: Edges::symmetric(14.0, 18.0),
                            gap: 10.0,
                            align: Align::Stretch,
                            ..LayoutProps::default()
                        },
                        children: right_children,
                    },
                ],
            }];
            LayoutCandidate {
                variant_index: 0,
                strategy_id: "hero_spotlight",
                strategy_name_zh: "主视觉聚焦构图",
                rationale: "左侧独立 HeroStage 聚焦仙盟徽章与战力，右侧以轻量化 SectionCard 呈现灵阵进度与宝库条带，视觉主次分明。".to_owned(),
                spec: wrap_root_shell(brief, style, body),
            }
        }
        1 => {
            // Variant 1: Classic asymmetric interactive split (Left 2x2 Treasury Card + Right Development Dashboard)
            let slot_nodes = brief
                .items
                .iter()
                .take(4)
                .enumerate()
                .map(|(i, it)| make_item_slot(i, it, 96.0))
                .collect();
            let mut right_children = vec![
                UINode::Row {
                    id: "guild_hdr_row".to_owned(),
                    skin: None,
                    layout: LayoutProps {
                        width: SizeSpec::Fill,
                        height: SizeSpec::Fixed(28.0),
                        align: Align::Center,
                        justify: Justify::SpaceBetween,
                        ..LayoutProps::default()
                    },
                    children: vec![
                        UINode::Label {
                            id: "guild_name".to_owned(),
                            text: hero.name.clone(),
                            role: LabelRole::Subtitle,
                            align: TextAlign::Left,
                            color_override: None,
                            layout: LayoutProps::default(),
                        },
                        UINode::Badge {
                            id: "guild_lvl_badge".to_owned(),
                            text: hero.level_badge.clone().unwrap_or_else(|| "四阶".to_owned()),
                            accent: Some(style.palette.danger),
                            layout: LayoutProps {
                                width: SizeSpec::Fixed(86.0),
                                height: SizeSpec::Fixed(24.0),
                                ..LayoutProps::default()
                            },
                        },
                    ],
                },
                UINode::Label {
                    id: "guild_sub".to_owned(),
                    text: brief.subtitle.clone().unwrap_or_default(),
                    role: LabelRole::Caption,
                    align: TextAlign::Left,
                    color_override: None,
                    layout: LayoutProps {
                        width: SizeSpec::Fill,
                        height: SizeSpec::Fixed(20.0),
                        ..LayoutProps::default()
                    },
                },
                UINode::Divider {
                    id: "guild_div".to_owned(),
                    title: Some("发展指标".to_owned()),
                    layout: LayoutProps {
                        width: SizeSpec::Fill,
                        height: SizeSpec::Fixed(24.0),
                        ..LayoutProps::default()
                    },
                },
            ];
            right_children.extend(make_stat_bars(&brief.stats, "guild_b"));
            for (i, tr) in brief.traits.iter().take(2).enumerate() {
                right_children.push(UINode::Label {
                    id: format!("guild_trait_{i}"),
                    text: tr.clone(),
                    role: LabelRole::Caption,
                    align: TextAlign::Left,
                    color_override: None,
                    layout: LayoutProps {
                        width: SizeSpec::Fill,
                        height: SizeSpec::Fixed(18.0),
                        ..LayoutProps::default()
                    },
                });
            }

            let body = vec![UINode::Row {
                id: "guild_interactive_split".to_owned(),
                skin: None,
                layout: LayoutProps {
                    width: SizeSpec::Fill,
                    height: SizeSpec::Fill,
                    gap: 16.0,
                    align: Align::Stretch,
                    ..LayoutProps::default()
                },
                children: vec![
                    UINode::Panel {
                        id: "guild_vault_card".to_owned(),
                        title: None,
                        panel_style: PanelStyle::SectionCard,
                        nine_slice: true,
                        close_button: Some(false),
                        skin: None,
                        bubble_tail: BubbleTail::None,
                        layout: LayoutProps {
                            width: SizeSpec::Fixed(282.0),
                            height: SizeSpec::Fill,
                            padding: Edges::symmetric(14.0, 16.0),
                            gap: 12.0,
                            align: Align::Stretch,
                            ..LayoutProps::default()
                        },
                        children: vec![
                            UINode::Divider {
                                id: "vault_title_div".to_owned(),
                                title: Some("宗门灵宝 4/4".to_owned()),
                                layout: LayoutProps {
                                    width: SizeSpec::Fill,
                                    height: SizeSpec::Fixed(24.0),
                                    ..LayoutProps::default()
                                },
                            },
                            UINode::Grid {
                                id: "vault_grid".to_owned(),
                                columns: 2,
                                layout: LayoutProps {
                                    width: SizeSpec::Fill,
                                    height: SizeSpec::Fill,
                                    gap: 12.0,
                                    align: Align::Center,
                                    ..LayoutProps::default()
                                },
                                children: slot_nodes,
                            },
                        ],
                    },
                    UINode::Panel {
                        id: "guild_status_card".to_owned(),
                        title: None,
                        panel_style: PanelStyle::SectionCard,
                        nine_slice: true,
                        close_button: Some(false),
                        skin: None,
                        bubble_tail: BubbleTail::None,
                        layout: LayoutProps {
                            width: SizeSpec::Fill,
                            height: SizeSpec::Fill,
                            padding: Edges::symmetric(14.0, 18.0),
                            gap: 10.0,
                            align: Align::Stretch,
                            ..LayoutProps::default()
                        },
                        children: right_children,
                    },
                ],
            }];
            LayoutCandidate {
                variant_index: 1,
                strategy_id: "interactive_split",
                strategy_name_zh: "双栏交互面板",
                rationale: "左宝库 2×2 物品格 + 右仙盟进度卡片，子容器去重降权为 SectionCard，适合高频捐献与查看。".to_owned(),
                spec: wrap_root_shell(brief, style, body),
            }
        }
        _ => {
            // Variant 2: Top HeroBanner summary + Bottom wide 2-card dashboard
            let banner = UINode::Panel {
                id: "guild_hero_banner".to_owned(),
                title: None,
                panel_style: PanelStyle::HeroBanner,
                nine_slice: true,
                close_button: Some(false),
                skin: None,
                bubble_tail: BubbleTail::None,
                layout: LayoutProps {
                    width: SizeSpec::Fill,
                    height: SizeSpec::Fixed(92.0),
                    padding: Edges::symmetric(12.0, 18.0),
                    gap: 4.0,
                    align: Align::Stretch,
                    ..LayoutProps::default()
                },
                children: vec![
                    UINode::Row {
                        id: "banner_top".to_owned(),
                        skin: None,
                        layout: LayoutProps {
                            width: SizeSpec::Fill,
                            height: SizeSpec::Fixed(30.0),
                            align: Align::Center,
                            justify: Justify::SpaceBetween,
                            ..LayoutProps::default()
                        },
                        children: vec![
                            UINode::Label {
                                id: "banner_title".to_owned(),
                                text: hero.name.clone(),
                                role: LabelRole::Subtitle,
                                align: TextAlign::Left,
                                color_override: None,
                                layout: LayoutProps::default(),
                            },
                            UINode::Badge {
                                id: "banner_pow".to_owned(),
                                text: hero.power_text.clone().unwrap_or_else(|| "战力 186,400".to_owned()),
                                accent: Some(style.palette.accent_primary),
                                layout: LayoutProps {
                                    width: SizeSpec::Fixed(142.0),
                                    height: SizeSpec::Fixed(26.0),
                                    ..LayoutProps::default()
                                },
                            },
                        ],
                    },
                    UINode::Label {
                        id: "banner_sub".to_owned(),
                        text: brief.subtitle.clone().unwrap_or_default(),
                        role: LabelRole::Caption,
                        align: TextAlign::Left,
                        color_override: None,
                        layout: LayoutProps {
                            width: SizeSpec::Fill,
                            height: SizeSpec::Fixed(20.0),
                            ..LayoutProps::default()
                        },
                    },
                ],
            };

            let items_strip = brief
                .items
                .iter()
                .take(4)
                .enumerate()
                .map(|(i, it)| make_item_slot(i, it, 92.0))
                .collect();

            let body = vec![
                banner,
                UINode::Panel {
                    id: "guild_dash_stats".to_owned(),
                    title: None,
                    panel_style: PanelStyle::SectionCard,
                    nine_slice: true,
                    close_button: Some(false),
                    skin: None,
                    bubble_tail: BubbleTail::None,
                    layout: LayoutProps {
                        width: SizeSpec::Fill,
                        height: SizeSpec::Fill,
                        padding: Edges::symmetric(12.0, 18.0),
                        gap: 8.0,
                        align: Align::Stretch,
                        ..LayoutProps::default()
                    },
                    children: {
                        let mut v = make_stat_bars(&brief.stats, "dash");
                        v.push(UINode::Divider {
                            id: "dash_vault_div".to_owned(),
                            title: Some("镇盟灵宝".to_owned()),
                            layout: LayoutProps {
                                width: SizeSpec::Fill,
                                height: SizeSpec::Fixed(24.0),
                                ..LayoutProps::default()
                            },
                        });
                        v.push(UINode::Row {
                            id: "dash_items".to_owned(),
                            skin: None,
                            layout: LayoutProps {
                                width: SizeSpec::Fill,
                                height: SizeSpec::Fixed(110.0),
                                gap: 18.0,
                                align: Align::Center,
                                justify: Justify::SpaceBetween,
                                ..LayoutProps::default()
                            },
                            children: items_strip,
                        });
                        v
                    },
                },
            ];
            LayoutCandidate {
                variant_index: 2,
                strategy_id: "top_banner_dashboard",
                strategy_name_zh: "顶栏仪表盘构图",
                rationale: "顶部 HeroBanner 横贯汇总战力与等级，下方单卡流式展开全部灵阵仪表与宝物条带。".to_owned(),
                spec: wrap_root_shell(brief, style, body),
            }
        }
    }
}

fn compose_inventory(brief: &UIBrief, style: &StyleDNA, variant: usize) -> LayoutCandidate {
    let featured = brief
        .items
        .iter()
        .find(|i| i.selected)
        .or_else(|| brief.items.first());
    let hero = brief.hero.clone().unwrap_or_else(|| HeroBrief {
        name: featured.map_or_else(|| "玄天法宝".to_owned(), |i| i.name.clone()),
        subtitle: featured.and_then(|i| i.description.clone()),
        level_badge: featured.and_then(|i| i.count.clone()),
        power_text: featured.and_then(|i| i.stats.first().cloned()),
        stars: 4,
        max_stars: 5,
        emblem: featured.map_or(SlotEmblem::JadeSword, |i| i.emblem),
        stamp_key: featured.and_then(|i| i.stamp_key.clone()),
    });

    match variant {
        0 => {
            // Variant 0: Left 3x3 Bag Grid (SectionCard) + Right Featured Artifact Inspector (HeroStage + Specs)
            let grid_items = brief
                .items
                .iter()
                .take(9)
                .enumerate()
                .map(|(i, it)| make_item_slot(i, it, 90.0))
                .collect();

            let mut detail_children = vec![
                make_hero_stage_node(&hero, SizeSpec::Fill, SizeSpec::Fixed(236.0)),
                UINode::Divider {
                    id: "inv_attr_div".to_owned(),
                    title: Some("法宝属性与特技".to_owned()),
                    layout: LayoutProps {
                        width: SizeSpec::Fill,
                        height: SizeSpec::Fixed(24.0),
                        ..LayoutProps::default()
                    },
                },
            ];
            if let Some(it) = featured {
                for (i, s) in it.stats.iter().take(2).enumerate() {
                    detail_children.push(UINode::Label {
                        id: format!("inv_stat_{i}"),
                        text: s.clone(),
                        role: LabelRole::Body,
                        align: TextAlign::Left,
                        color_override: None,
                        layout: LayoutProps {
                            width: SizeSpec::Fill,
                            height: SizeSpec::Fixed(22.0),
                            ..LayoutProps::default()
                        },
                    });
                }
            }
            for (i, tr) in brief.traits.iter().take(2).enumerate() {
                detail_children.push(UINode::Label {
                    id: format!("inv_trait_{i}"),
                    text: tr.clone(),
                    role: LabelRole::Caption,
                    align: TextAlign::Left,
                    color_override: None,
                    layout: LayoutProps {
                        width: SizeSpec::Fill,
                        height: SizeSpec::Fixed(20.0),
                        ..LayoutProps::default()
                    },
                });
            }
            detail_children.extend(make_stat_bars(&brief.stats, "inv"));

            let body = vec![UINode::Row {
                id: "inv_main_split".to_owned(),
                skin: None,
                layout: LayoutProps {
                    width: SizeSpec::Fill,
                    height: SizeSpec::Fill,
                    gap: 16.0,
                    align: Align::Stretch,
                    ..LayoutProps::default()
                },
                children: vec![
                    UINode::Panel {
                        id: "inv_grid_card".to_owned(),
                        title: None,
                        panel_style: PanelStyle::SectionCard,
                        nine_slice: true,
                        close_button: Some(false),
                        skin: None,
                        bubble_tail: BubbleTail::None,
                        layout: LayoutProps {
                            width: SizeSpec::Fixed(400.0),
                            height: SizeSpec::Fill,
                            padding: Edges::symmetric(14.0, 16.0),
                            gap: 10.0,
                            align: Align::Stretch,
                            ..LayoutProps::default()
                        },
                        children: vec![
                            UINode::Row {
                                id: "inv_cap_row".to_owned(),
                                skin: None,
                                layout: LayoutProps {
                                    width: SizeSpec::Fill,
                                    height: SizeSpec::Fixed(24.0),
                                    align: Align::Center,
                                    justify: Justify::SpaceBetween,
                                    ..LayoutProps::default()
                                },
                                children: vec![
                                    UINode::Label {
                                        id: "inv_grid_lbl".to_owned(),
                                        text: "灵囊藏品".to_owned(),
                                        role: LabelRole::Subtitle,
                                        align: TextAlign::Left,
                                        color_override: None,
                                        layout: LayoutProps::default(),
                                    },
                                    UINode::Badge {
                                        id: "inv_cap_badge".to_owned(),
                                        text: "36 / 60".to_owned(),
                                        accent: Some(style.palette.accent_secondary),
                                        layout: LayoutProps {
                                            width: SizeSpec::Fixed(72.0),
                                            height: SizeSpec::Fixed(22.0),
                                            ..LayoutProps::default()
                                        },
                                    },
                                ],
                            },
                            UINode::Grid {
                                id: "inv_item_grid".to_owned(),
                                columns: 3,
                                layout: LayoutProps {
                                    width: SizeSpec::Fill,
                                    height: SizeSpec::Fill,
                                    gap: 12.0,
                                    align: Align::Center,
                                    ..LayoutProps::default()
                                },
                                children: grid_items,
                            },
                        ],
                    },
                    UINode::Panel {
                        id: "inv_inspector_card".to_owned(),
                        title: None,
                        panel_style: PanelStyle::SectionCard,
                        nine_slice: true,
                        close_button: Some(false),
                        skin: None,
                        bubble_tail: BubbleTail::None,
                        layout: LayoutProps {
                            width: SizeSpec::Fill,
                            height: SizeSpec::Fill,
                            padding: Edges::symmetric(12.0, 16.0),
                            gap: 10.0,
                            align: Align::Stretch,
                            ..LayoutProps::default()
                        },
                        children: detail_children,
                    },
                ],
            }];
            LayoutCandidate {
                variant_index: 0,
                strategy_id: "bag_inspector_split",
                strategy_name_zh: "左格子右详情（经典RPG背包）",
                rationale: "左侧 3×3 藏品格网 + 右侧 HeroStage 法宝展示台与点线属性区，符合《神兵激活》与 RPG 背包心智。".to_owned(),
                spec: wrap_root_shell(brief, style, body),
            }
        }
        1 => {
            // Variant 1: Top Hero Showcase (`110905.png` inspired!) + Horizontal Rarity Strip + Clean Bottom Lore Card
            let strip = brief
                .items
                .iter()
                .take(6)
                .enumerate()
                .map(|(i, it)| make_item_slot(i, it, 92.0))
                .collect();
            let mut lore_children = vec![UINode::Divider {
                id: "inv_skill_div".to_owned(),
                title: Some("技能介绍".to_owned()),
                layout: LayoutProps {
                    width: SizeSpec::Fill,
                    height: SizeSpec::Fixed(24.0),
                    ..LayoutProps::default()
                },
            }];
            for (i, tr) in brief.traits.iter().take(2).enumerate() {
                lore_children.push(UINode::Label {
                    id: format!("inv_v1_tr_{i}"),
                    text: tr.clone(),
                    role: LabelRole::Body,
                    align: TextAlign::Left,
                    color_override: None,
                    layout: LayoutProps {
                        width: SizeSpec::Fill,
                        height: SizeSpec::Fixed(22.0),
                        ..LayoutProps::default()
                    },
                });
            }

            let body = vec![
                make_hero_stage_node(&hero, SizeSpec::Fill, SizeSpec::Fixed(226.0)),
                UINode::Row {
                    id: "inv_carousel_strip".to_owned(),
                    skin: None,
                    layout: LayoutProps {
                        width: SizeSpec::Fill,
                        height: SizeSpec::Fixed(110.0),
                        gap: 14.0,
                        align: Align::Center,
                        justify: Justify::SpaceBetween,
                        ..LayoutProps::default()
                    },
                    children: strip,
                },
                UINode::Panel {
                    id: "inv_lore_card".to_owned(),
                    title: None,
                    panel_style: PanelStyle::SectionCard,
                    nine_slice: true,
                    close_button: Some(false),
                    skin: None,
                    bubble_tail: BubbleTail::None,
                    layout: LayoutProps {
                        width: SizeSpec::Fill,
                        height: SizeSpec::Fill,
                        padding: Edges::symmetric(12.0, 18.0),
                        gap: 8.0,
                        align: Align::Stretch,
                        ..LayoutProps::default()
                    },
                    children: lore_children,
                },
            ];
            LayoutCandidate {
                variant_index: 1,
                strategy_id: "artifact_showcase_vertical",
                strategy_name_zh: "神兵焦点展示构图",
                rationale: "致敬参考图《神兵激活》：顶部大光晕展示台 + 中部横排法宝选条 + 底部清爽点线技能卡。".to_owned(),
                spec: wrap_root_shell(brief, style, body),
            }
        }
        _ => {
            // Variant 2: Compact 4x2 Wide Vault Grid + Slim Top Currency/Selected Hero Banner
            let grid_items = brief
                .items
                .iter()
                .take(8)
                .enumerate()
                .map(|(i, it)| make_item_slot(i, it, 98.0))
                .collect();
            let body = vec![
                UINode::Panel {
                    id: "inv_summary_banner".to_owned(),
                    title: None,
                    panel_style: PanelStyle::HeroBanner,
                    nine_slice: true,
                    close_button: Some(false),
                    skin: None,
                    bubble_tail: BubbleTail::None,
                    layout: LayoutProps {
                        width: SizeSpec::Fill,
                        height: SizeSpec::Fixed(80.0),
                        padding: Edges::symmetric(10.0, 18.0),
                        gap: 4.0,
                        align: Align::Stretch,
                        ..LayoutProps::default()
                    },
                    children: vec![
                        UINode::Row {
                            id: "inv_ban_row".to_owned(),
                            skin: None,
                            layout: LayoutProps {
                                width: SizeSpec::Fill,
                                height: SizeSpec::Fixed(28.0),
                                align: Align::Center,
                                justify: Justify::SpaceBetween,
                                ..LayoutProps::default()
                            },
                            children: vec![
                                UINode::Label {
                                    id: "inv_sel_lbl".to_owned(),
                                    text: format!("当前选中：{}", hero.name),
                                    role: LabelRole::Subtitle,
                                    align: TextAlign::Left,
                                    color_override: None,
                                    layout: LayoutProps::default(),
                                },
                                UINode::Badge {
                                    id: "inv_sel_pow".to_owned(),
                                    text: hero.power_text.clone().unwrap_or_else(|| "+5,020".to_owned()),
                                    accent: Some(style.palette.accent_primary),
                                    layout: LayoutProps {
                                        width: SizeSpec::Fixed(136.0),
                                        height: SizeSpec::Fixed(24.0),
                                        ..LayoutProps::default()
                                    },
                                },
                            ],
                        },
                        UINode::Label {
                            id: "inv_cur_lbl".to_owned(),
                            text: brief.subtitle.clone().unwrap_or_default(),
                            role: LabelRole::Caption,
                            align: TextAlign::Left,
                            color_override: None,
                            layout: LayoutProps {
                                width: SizeSpec::Fill,
                                height: SizeSpec::Fixed(18.0),
                                ..LayoutProps::default()
                            },
                        },
                    ],
                },
                UINode::Panel {
                    id: "inv_wide_vault".to_owned(),
                    title: None,
                    panel_style: PanelStyle::SectionCard,
                    nine_slice: true,
                    close_button: Some(false),
                    skin: None,
                    bubble_tail: BubbleTail::None,
                    layout: LayoutProps {
                        width: SizeSpec::Fill,
                        height: SizeSpec::Fill,
                        padding: Edges::symmetric(16.0, 20.0),
                        gap: 12.0,
                        align: Align::Stretch,
                        ..LayoutProps::default()
                    },
                    children: vec![UINode::Grid {
                        id: "inv_wide_grid".to_owned(),
                        columns: 4,
                        layout: LayoutProps {
                            width: SizeSpec::Fill,
                            height: SizeSpec::Fill,
                            gap: 16.0,
                            align: Align::Center,
                            ..LayoutProps::default()
                        },
                        children: grid_items,
                    }],
                },
            ];
            LayoutCandidate {
                variant_index: 2,
                strategy_id: "wide_vault_grid",
                strategy_name_zh: "宽幅四列宝库网格",
                rationale: "顶部选中法宝横幅 + 下方四列高容量藏品网格，最大化同屏物品浏览效率。".to_owned(),
                spec: wrap_root_shell(brief, style, body),
            }
        }
    }
}

fn compose_character(brief: &UIBrief, style: &StyleDNA, variant: usize) -> LayoutCandidate {
    let hero = brief.hero.clone().unwrap_or(HeroBrief {
        name: brief.title.clone(),
        subtitle: brief.subtitle.clone(),
        level_badge: Some("金丹九层".to_owned()),
        power_text: Some("战力 1,234,567".to_owned()),
        stars: 5,
        max_stars: 5,
        emblem: SlotEmblem::JadeSword,
        stamp_key: None,
    });

    match variant {
        0 => {
            // Variant 0: Left Hero Portrait Stage + Right Stats, Equipment Strip, and Talent Section (`110742.png` inspired!)
            let equip_strip = brief
                .items
                .iter()
                .take(4)
                .enumerate()
                .map(|(i, it)| make_item_slot(i, it, 88.0))
                .collect();

            let mut right_children = vec![
                UINode::Divider {
                    id: "char_stat_div".to_owned(),
                    title: Some("核心修为属性".to_owned()),
                    layout: LayoutProps {
                        width: SizeSpec::Fill,
                        height: SizeSpec::Fixed(24.0),
                        ..LayoutProps::default()
                    },
                },
            ];
            right_children.extend(make_stat_bars(&brief.stats, "char"));
            for (i, tr) in brief.traits.iter().take(2).enumerate() {
                right_children.push(UINode::Label {
                    id: format!("char_trait_{i}"),
                    text: tr.clone(),
                    role: if i == 0 {
                        LabelRole::Body
                    } else {
                        LabelRole::Caption
                    },
                    align: TextAlign::Left,
                    color_override: None,
                    layout: LayoutProps {
                        width: SizeSpec::Fill,
                        height: SizeSpec::Fixed(20.0),
                        ..LayoutProps::default()
                    },
                });
            }
            right_children.push(UINode::Divider {
                id: "char_eq_div".to_owned(),
                title: Some("本命装备".to_owned()),
                layout: LayoutProps {
                    width: SizeSpec::Fill,
                    height: SizeSpec::Fixed(24.0),
                    ..LayoutProps::default()
                },
            });
            right_children.push(UINode::Row {
                id: "char_equip_row".to_owned(),
                skin: None,
                layout: LayoutProps {
                    width: SizeSpec::Fill,
                    height: SizeSpec::Fixed(104.0),
                    gap: 14.0,
                    align: Align::Center,
                    justify: Justify::SpaceBetween,
                    ..LayoutProps::default()
                },
                children: equip_strip,
            });

            let body = vec![UINode::Row {
                id: "char_hero_split".to_owned(),
                skin: None,
                layout: LayoutProps {
                    width: SizeSpec::Fill,
                    height: SizeSpec::Fill,
                    gap: 18.0,
                    align: Align::Stretch,
                    ..LayoutProps::default()
                },
                children: vec![
                    make_hero_stage_node(&hero, SizeSpec::Fixed(304.0), SizeSpec::Fill),
                    UINode::Panel {
                        id: "char_attr_card".to_owned(),
                        title: None,
                        panel_style: PanelStyle::SectionCard,
                        nine_slice: true,
                        close_button: Some(false),
                        skin: None,
                        bubble_tail: BubbleTail::None,
                        layout: LayoutProps {
                            width: SizeSpec::Fill,
                            height: SizeSpec::Fill,
                            padding: Edges::symmetric(12.0, 18.0),
                            gap: 8.0,
                            align: Align::Stretch,
                            ..LayoutProps::default()
                        },
                        children: right_children,
                    },
                ],
            }];
            LayoutCandidate {
                variant_index: 0,
                strategy_id: "portrait_left_stats_right",
                strategy_name_zh: "左立绘右属性（经典角色面板）",
                rationale: "致敬国风角色面板：左侧高占比 HeroStage 呈现角色星级与战力，右侧清爽卡片整合三条核心槽与四格装备。".to_owned(),
                spec: wrap_root_shell(brief, style, body),
            }
        }
        1 => {
            // Variant 1: Left Equip Rail + Center Hero Stage + Right Attributes Card (3-column RPG character sheet!)
            let equip_col = brief
                .items
                .iter()
                .take(4)
                .enumerate()
                .map(|(i, it)| make_item_slot(i, it, 84.0))
                .collect();

            let mut stats_col = vec![UINode::Divider {
                id: "char_v1_div".to_owned(),
                title: Some("战力属性".to_owned()),
                layout: LayoutProps {
                    width: SizeSpec::Fill,
                    height: SizeSpec::Fixed(24.0),
                    ..LayoutProps::default()
                },
            }];
            stats_col.extend(make_stat_bars(&brief.stats, "char_v1"));
            for (i, tr) in brief.traits.iter().take(2).enumerate() {
                stats_col.push(UINode::Label {
                    id: format!("char_v1_tr_{i}"),
                    text: tr.clone(),
                    role: LabelRole::Caption,
                    align: TextAlign::Left,
                    color_override: None,
                    layout: LayoutProps {
                        width: SizeSpec::Fill,
                        height: SizeSpec::Fixed(20.0),
                        ..LayoutProps::default()
                    },
                });
            }

            let body = vec![UINode::Row {
                id: "char_tri_layout".to_owned(),
                skin: None,
                layout: LayoutProps {
                    width: SizeSpec::Fill,
                    height: SizeSpec::Fill,
                    gap: 14.0,
                    align: Align::Stretch,
                    ..LayoutProps::default()
                },
                children: vec![
                    UINode::Panel {
                        id: "char_equip_rail".to_owned(),
                        title: None,
                        panel_style: PanelStyle::SectionCard,
                        nine_slice: true,
                        close_button: Some(false),
                        skin: None,
                        bubble_tail: BubbleTail::None,
                        layout: LayoutProps {
                            width: SizeSpec::Fixed(118.0),
                            height: SizeSpec::Fill,
                            padding: Edges::symmetric(10.0, 12.0),
                            gap: 8.0,
                            align: Align::Center,
                            justify: Justify::SpaceBetween,
                            ..LayoutProps::default()
                        },
                        children: equip_col,
                    },
                    make_hero_stage_node(&hero, SizeSpec::Fixed(272.0), SizeSpec::Fill),
                    UINode::Panel {
                        id: "char_stats_panel".to_owned(),
                        title: None,
                        panel_style: PanelStyle::SectionCard,
                        nine_slice: true,
                        close_button: Some(false),
                        skin: None,
                        bubble_tail: BubbleTail::None,
                        layout: LayoutProps {
                            width: SizeSpec::Fill,
                            height: SizeSpec::Fill,
                            padding: Edges::symmetric(14.0, 16.0),
                            gap: 10.0,
                            align: Align::Stretch,
                            ..LayoutProps::default()
                        },
                        children: stats_col,
                    },
                ],
            }];
            LayoutCandidate {
                variant_index: 1,
                strategy_id: "tri_column_character",
                strategy_name_zh: "三栏装备居中立绘构图",
                rationale: "左装备纵列 + 居中主角光晕台 + 右侧修为数值卡，三段构图一眼辨清核心焦点。".to_owned(),
                spec: wrap_root_shell(brief, style, body),
            }
        }
        _ => {
            // Variant 2: Top HeroBanner + Bottom Balanced Two-Card Deck (Attributes + Equipped Relics)
            let equip_grid = brief
                .items
                .iter()
                .take(4)
                .enumerate()
                .map(|(i, it)| make_item_slot(i, it, 94.0))
                .collect();

            let body = vec![
                UINode::Panel {
                    id: "char_top_banner".to_owned(),
                    title: None,
                    panel_style: PanelStyle::HeroBanner,
                    nine_slice: true,
                    close_button: Some(false),
                    skin: None,
                    bubble_tail: BubbleTail::None,
                    layout: LayoutProps {
                        width: SizeSpec::Fill,
                        height: SizeSpec::Fixed(86.0),
                        padding: Edges::symmetric(12.0, 18.0),
                        gap: 4.0,
                        align: Align::Stretch,
                        ..LayoutProps::default()
                    },
                    children: vec![
                        UINode::Row {
                            id: "char_ban_hdr".to_owned(),
                            skin: None,
                            layout: LayoutProps {
                                width: SizeSpec::Fill,
                                height: SizeSpec::Fixed(28.0),
                                align: Align::Center,
                                justify: Justify::SpaceBetween,
                                ..LayoutProps::default()
                            },
                            children: vec![
                                UINode::Label {
                                    id: "char_ban_name".to_owned(),
                                    text: hero.name.clone(),
                                    role: LabelRole::Subtitle,
                                    align: TextAlign::Left,
                                    color_override: None,
                                    layout: LayoutProps::default(),
                                },
                                UINode::Badge {
                                    id: "char_ban_pow".to_owned(),
                                    text: hero.power_text.clone().unwrap_or_else(|| "战力 1,234,567".to_owned()),
                                    accent: Some(style.palette.accent_primary),
                                    layout: LayoutProps {
                                        width: SizeSpec::Fixed(148.0),
                                        height: SizeSpec::Fixed(26.0),
                                        ..LayoutProps::default()
                                    },
                                },
                            ],
                        },
                        UINode::Label {
                            id: "char_ban_sub".to_owned(),
                            text: brief.subtitle.clone().unwrap_or_default(),
                            role: LabelRole::Caption,
                            align: TextAlign::Left,
                            color_override: None,
                            layout: LayoutProps {
                                width: SizeSpec::Fill,
                                height: SizeSpec::Fixed(18.0),
                                ..LayoutProps::default()
                            },
                        },
                    ],
                },
                UINode::Row {
                    id: "char_bottom_deck".to_owned(),
                    skin: None,
                    layout: LayoutProps {
                        width: SizeSpec::Fill,
                        height: SizeSpec::Fill,
                        gap: 16.0,
                        align: Align::Stretch,
                        ..LayoutProps::default()
                    },
                    children: vec![
                        UINode::Panel {
                            id: "char_deck_stats".to_owned(),
                            title: None,
                            panel_style: PanelStyle::SectionCard,
                            nine_slice: true,
                            close_button: Some(false),
                            skin: None,
                            bubble_tail: BubbleTail::None,
                            layout: LayoutProps {
                                width: SizeSpec::Fill,
                                height: SizeSpec::Fill,
                                padding: Edges::symmetric(14.0, 18.0),
                                gap: 10.0,
                                align: Align::Stretch,
                                ..LayoutProps::default()
                            },
                            children: make_stat_bars(&brief.stats, "char_v2"),
                        },
                        UINode::Panel {
                            id: "char_deck_equip".to_owned(),
                            title: None,
                            panel_style: PanelStyle::SectionCard,
                            nine_slice: true,
                            close_button: Some(false),
                            skin: None,
                            bubble_tail: BubbleTail::None,
                            layout: LayoutProps {
                                width: SizeSpec::Fixed(288.0),
                                height: SizeSpec::Fill,
                                padding: Edges::symmetric(14.0, 16.0),
                                gap: 10.0,
                                align: Align::Stretch,
                                ..LayoutProps::default()
                            },
                            children: vec![
                                UINode::Divider {
                                    id: "char_v2_eq_div".to_owned(),
                                    title: Some("四象装备".to_owned()),
                                    layout: LayoutProps {
                                        width: SizeSpec::Fill,
                                        height: SizeSpec::Fixed(24.0),
                                        ..LayoutProps::default()
                                    },
                                },
                                UINode::Grid {
                                    id: "char_v2_grid".to_owned(),
                                    columns: 2,
                                    layout: LayoutProps {
                                        width: SizeSpec::Fill,
                                        height: SizeSpec::Fill,
                                        gap: 12.0,
                                        align: Align::Center,
                                        ..LayoutProps::default()
                                    },
                                    children: equip_grid,
                                },
                            ],
                        },
                    ],
                },
            ];
            LayoutCandidate {
                variant_index: 2,
                strategy_id: "banner_attribute_deck",
                strategy_name_zh: "顶部战力横幅双卡构图",
                rationale: "顶部战力境界横幅 + 下方左右双卡分离数值与装备，适合数值密集型角色界面。".to_owned(),
                spec: wrap_root_shell(brief, style, body),
            }
        }
    }
}

fn compose_quest_log(brief: &UIBrief, style: &StyleDNA, variant: usize) -> LayoutCandidate {
    let selected_q = brief
        .quests
        .iter()
        .find(|q| q.selected)
        .or_else(|| brief.quests.first());

    let difficulty_color = |diff: &str| -> Color {
        if diff.contains("困难") || diff.contains("绝") {
            style.palette.danger
        } else if diff.contains("简单") {
            style.palette.success
        } else {
            style.palette.accent_secondary
        }
    };

    let build_quest_list_items = |include_action: bool| -> Vec<UINode> {
        brief
            .quests
            .iter()
            .take(4)
            .enumerate()
            .map(|(i, q)| UINode::ListItem {
                id: format!("quest_item_{i}"),
                title: q.title.clone(),
                subtitle: Some(q.summary.clone()),
                badge_text: Some(q.difficulty.clone()),
                action_label: if include_action {
                    Some(q.progress_text.clone())
                } else {
                    None
                },
                selected: q.selected,
                accent: Some(difficulty_color(&q.difficulty)),
                emblem: q.emblem,
                stamp_key: None,
                pill_style: false,
                layout: LayoutProps {
                    width: SizeSpec::Fill,
                    height: SizeSpec::Fixed(72.0),
                    ..LayoutProps::default()
                },
            })
            .collect()
    };

    let reward_slots: Vec<UINode> = brief
        .items
        .iter()
        .take(3)
        .enumerate()
        .map(|(i, it)| make_item_slot(i, it, 88.0))
        .collect();

    let build_detail_card = || -> UINode {
        let mut children = Vec::new();
        if let Some(q) = selected_q {
            children.push(UINode::Row {
                id: "quest_det_hdr".to_owned(),
                skin: None,
                layout: LayoutProps {
                    width: SizeSpec::Fill,
                    height: SizeSpec::Fixed(28.0),
                    align: Align::Center,
                    justify: Justify::SpaceBetween,
                    ..LayoutProps::default()
                },
                children: vec![
                    UINode::Label {
                        id: "quest_det_title".to_owned(),
                        text: q.title.clone(),
                        role: LabelRole::Subtitle,
                        align: TextAlign::Left,
                        color_override: None,
                        layout: LayoutProps::default(),
                    },
                    UINode::Badge {
                        id: "quest_det_diff".to_owned(),
                        text: q.difficulty.clone(),
                        accent: Some(difficulty_color(&q.difficulty)),
                        layout: LayoutProps {
                            width: SizeSpec::Fixed(68.0),
                            height: SizeSpec::Fixed(24.0),
                            ..LayoutProps::default()
                        },
                    },
                ],
            });
            children.push(UINode::Divider {
                id: "quest_lore_div".to_owned(),
                title: Some("委托详情".to_owned()),
                layout: LayoutProps {
                    width: SizeSpec::Fill,
                    height: SizeSpec::Fixed(24.0),
                    ..LayoutProps::default()
                },
            });
            for (i, tr) in brief.traits.iter().take(2).enumerate() {
                children.push(UINode::Label {
                    id: format!("quest_lore_{i}"),
                    text: tr.clone(),
                    role: if i == 0 {
                        LabelRole::Body
                    } else {
                        LabelRole::Caption
                    },
                    align: TextAlign::Left,
                    color_override: None,
                    layout: LayoutProps {
                        width: SizeSpec::Fill,
                        height: SizeSpec::Fixed(22.0),
                        ..LayoutProps::default()
                    },
                });
            }
            children.push(UINode::ProgressBar {
                id: "quest_obj_bar".to_owned(),
                value: q.progress,
                label: Some(format!("{}  ({})", q.objective, q.progress_text)),
                fill_style: ProgressStyle::Energy,
                segments: Some(4),
                layout: LayoutProps {
                    width: SizeSpec::Fill,
                    height: SizeSpec::Fixed(28.0),
                    ..LayoutProps::default()
                },
            });
        }
        children.push(UINode::Divider {
            id: "quest_rew_div".to_owned(),
            title: Some("委托报酬".to_owned()),
            layout: LayoutProps {
                width: SizeSpec::Fill,
                height: SizeSpec::Fixed(24.0),
                ..LayoutProps::default()
            },
        });
        children.push(UINode::Row {
            id: "quest_rewards_strip".to_owned(),
            skin: None,
            layout: LayoutProps {
                width: SizeSpec::Fill,
                height: SizeSpec::Fixed(106.0),
                gap: 16.0,
                align: Align::Center,
                justify: Justify::Start,
                ..LayoutProps::default()
            },
            children: reward_slots.clone(),
        });

        UINode::Panel {
            id: "quest_detail_card".to_owned(),
            title: None,
            panel_style: PanelStyle::SectionCard,
            nine_slice: true,
            close_button: Some(false),
            skin: None,
            bubble_tail: BubbleTail::None,
            layout: LayoutProps {
                width: SizeSpec::Fill,
                height: SizeSpec::Fill,
                padding: Edges::symmetric(14.0, 18.0),
                gap: 10.0,
                align: Align::Stretch,
                ..LayoutProps::default()
            },
            children,
        }
    };

    match variant {
        0 => {
            // Variant 0: Classic Master-Detail Split (Left scrollable Quest List + Right Lore & Rewards)
            let body = vec![UINode::Row {
                id: "quest_master_detail".to_owned(),
                skin: None,
                layout: LayoutProps {
                    width: SizeSpec::Fill,
                    height: SizeSpec::Fill,
                    gap: 16.0,
                    align: Align::Stretch,
                    ..LayoutProps::default()
                },
                children: vec![
                    UINode::Panel {
                        id: "quest_list_card".to_owned(),
                        title: None,
                        panel_style: PanelStyle::SectionCard,
                        nine_slice: true,
                        close_button: Some(false),
                        skin: None,
                        bubble_tail: BubbleTail::None,
                        layout: LayoutProps {
                            width: SizeSpec::Fixed(372.0),
                            height: SizeSpec::Fill,
                            padding: Edges::symmetric(12.0, 12.0),
                            gap: 10.0,
                            align: Align::Stretch,
                            ..LayoutProps::default()
                        },
                        children: build_quest_list_items(false),
                    },
                    build_detail_card(),
                ],
            }];
            LayoutCandidate {
                variant_index: 0,
                strategy_id: "master_detail_quest",
                strategy_name_zh: "左列表右详情（经典任务志）",
                rationale: "左侧清爽 ListItem 委托列表（含难度徽章与高亮选中态），右侧独立详情卡与报酬条带，信息层级一眼明了。".to_owned(),
                spec: wrap_root_shell(brief, style, body),
            }
        }
        1 => {
            // Variant 1: Featured Bounty Top Banner + Full-Width Actionable List Rows (Quick Claim Board!)
            let top_hero = UINode::Panel {
                id: "quest_featured_banner".to_owned(),
                title: None,
                panel_style: PanelStyle::HeroBanner,
                nine_slice: true,
                close_button: Some(false),
                skin: None,
                bubble_tail: BubbleTail::None,
                layout: LayoutProps {
                    width: SizeSpec::Fill,
                    height: SizeSpec::Fixed(86.0),
                    padding: Edges::symmetric(12.0, 18.0),
                    gap: 6.0,
                    align: Align::Stretch,
                    ..LayoutProps::default()
                },
                children: vec![
                    UINode::Row {
                        id: "q_ban_top".to_owned(),
                        skin: None,
                        layout: LayoutProps {
                            width: SizeSpec::Fill,
                            height: SizeSpec::Fixed(26.0),
                            align: Align::Center,
                            justify: Justify::SpaceBetween,
                            ..LayoutProps::default()
                        },
                        children: vec![
                            UINode::Label {
                                id: "q_ban_title".to_owned(),
                                text: "每日宗门悬赏总进度".to_owned(),
                                role: LabelRole::Subtitle,
                                align: TextAlign::Left,
                                color_override: None,
                                layout: LayoutProps::default(),
                            },
                            UINode::Badge {
                                id: "q_ban_cnt".to_owned(),
                                text: "已完成 3 / 5".to_owned(),
                                accent: Some(style.palette.accent_primary),
                                layout: LayoutProps {
                                    width: SizeSpec::Fixed(108.0),
                                    height: SizeSpec::Fixed(24.0),
                                    ..LayoutProps::default()
                                },
                            },
                        ],
                    },
                    UINode::ProgressBar {
                        id: "q_daily_bar".to_owned(),
                        value: 0.60,
                        label: Some("天道活跃度  60 / 100".to_owned()),
                        fill_style: ProgressStyle::Xp,
                        segments: Some(5),
                        layout: LayoutProps {
                            width: SizeSpec::Fill,
                            height: SizeSpec::Fixed(26.0),
                            ..LayoutProps::default()
                        },
                    },
                ],
            };

            let body = vec![
                top_hero,
                UINode::Panel {
                    id: "quest_board_rows".to_owned(),
                    title: None,
                    panel_style: PanelStyle::SectionCard,
                    nine_slice: true,
                    close_button: Some(false),
                    skin: None,
                    bubble_tail: BubbleTail::None,
                    layout: LayoutProps {
                        width: SizeSpec::Fill,
                        height: SizeSpec::Fill,
                        padding: Edges::symmetric(12.0, 14.0),
                        gap: 10.0,
                        align: Align::Stretch,
                        ..LayoutProps::default()
                    },
                    children: build_quest_list_items(true),
                },
            ];
            LayoutCandidate {
                variant_index: 1,
                strategy_id: "bounty_board_rows",
                strategy_name_zh: "悬赏榜横排快领构图",
                rationale: "顶部活跃度总览横幅 + 下方全宽任务条目行内直出状态按钮，适合手游日常悬赏快速打卡。".to_owned(),
                spec: wrap_root_shell(brief, style, body),
            }
        }
        _ => {
            // Variant 2: Detail Left + Compact Quest Switcher Right (Reversed narrative focus)
            let body = vec![UINode::Row {
                id: "quest_narrative_split".to_owned(),
                skin: None,
                layout: LayoutProps {
                    width: SizeSpec::Fill,
                    height: SizeSpec::Fill,
                    gap: 16.0,
                    align: Align::Stretch,
                    ..LayoutProps::default()
                },
                children: vec![
                    build_detail_card(),
                    UINode::Panel {
                        id: "quest_rail_right".to_owned(),
                        title: None,
                        panel_style: PanelStyle::SectionCard,
                        nine_slice: true,
                        close_button: Some(false),
                        skin: None,
                        bubble_tail: BubbleTail::None,
                        layout: LayoutProps {
                            width: SizeSpec::Fixed(348.0),
                            height: SizeSpec::Fill,
                            padding: Edges::symmetric(12.0, 12.0),
                            gap: 10.0,
                            align: Align::Stretch,
                            ..LayoutProps::default()
                        },
                        children: build_quest_list_items(false),
                    },
                ],
            }];
            LayoutCandidate {
                variant_index: 2,
                strategy_id: "narrative_left_switcher_right",
                strategy_name_zh: "左剧情主卡右切换栏",
                rationale: "将剧情详情与奖励前置到左侧主阅读区，右侧作为轻量委托切换列表，强化叙事代入感。".to_owned(),
                spec: wrap_root_shell(brief, style, body),
            }
        }
    }
}

fn compose_settings(brief: &UIBrief, style: &StyleDNA, variant: usize) -> LayoutCandidate {
    let mut sliders = Vec::new();
    let mut toggles = Vec::new();
    for (idx, s) in brief.settings.iter().enumerate() {
        match &s.control {
            SettingControl::Slider { value, display } => sliders.push(UINode::Slider {
                id: format!("set_slider_{idx}"),
                label: s.label.clone(),
                value: *value,
                value_text: display.clone(),
                layout: LayoutProps {
                    width: SizeSpec::Fill,
                    height: SizeSpec::Fixed(58.0),
                    ..LayoutProps::default()
                },
            }),
            SettingControl::Toggle { checked } => toggles.push(UINode::ToggleSwitch {
                id: format!("set_toggle_{idx}"),
                label: s.label.clone(),
                description: s.description.clone(),
                checked: *checked,
                layout: LayoutProps {
                    width: SizeSpec::Fill,
                    height: SizeSpec::Fixed(58.0),
                    ..LayoutProps::default()
                },
            }),
        }
    }

    match variant {
        0 => {
            // Variant 0: Clean Two-Card Grouped Settings (Left Sliders Audio/Quality + Right Gameplay Toggles)
            let mut left_children = vec![UINode::Divider {
                id: "set_grp_audio".to_owned(),
                title: Some("音画与性能调节".to_owned()),
                layout: LayoutProps {
                    width: SizeSpec::Fill,
                    height: SizeSpec::Fixed(26.0),
                    ..LayoutProps::default()
                },
            }];
            left_children.extend(sliders);
            left_children.push(UINode::Divider {
                id: "set_grp_profile".to_owned(),
                title: Some("当前画质档位".to_owned()),
                layout: LayoutProps {
                    width: SizeSpec::Fill,
                    height: SizeSpec::Fixed(26.0),
                    ..LayoutProps::default()
                },
            });
            left_children.push(UINode::Label {
                id: "set_profile_note".to_owned(),
                text: brief
                    .subtitle
                    .clone()
                    .unwrap_or_else(|| "高帧率国风渲染 · 推荐配置".to_owned()),
                role: LabelRole::Caption,
                align: TextAlign::Left,
                color_override: None,
                layout: LayoutProps {
                    width: SizeSpec::Fill,
                    height: SizeSpec::Fixed(22.0),
                    ..LayoutProps::default()
                },
            });

            let mut right_children = vec![UINode::Divider {
                id: "set_grp_toggles".to_owned(),
                title: Some("交互与推送开关".to_owned()),
                layout: LayoutProps {
                    width: SizeSpec::Fill,
                    height: SizeSpec::Fixed(26.0),
                    ..LayoutProps::default()
                },
            }];
            right_children.extend(toggles);

            let body = vec![UINode::Row {
                id: "settings_two_col".to_owned(),
                skin: None,
                layout: LayoutProps {
                    width: SizeSpec::Fill,
                    height: SizeSpec::Fill,
                    gap: 18.0,
                    align: Align::Stretch,
                    ..LayoutProps::default()
                },
                children: vec![
                    UINode::Panel {
                        id: "settings_sliders_card".to_owned(),
                        title: None,
                        panel_style: PanelStyle::SectionCard,
                        nine_slice: true,
                        close_button: Some(false),
                        skin: None,
                        bubble_tail: BubbleTail::None,
                        layout: LayoutProps {
                            width: SizeSpec::Fixed(376.0),
                            height: SizeSpec::Fill,
                            padding: Edges::symmetric(16.0, 20.0),
                            gap: 14.0,
                            align: Align::Stretch,
                            ..LayoutProps::default()
                        },
                        children: left_children,
                    },
                    UINode::Panel {
                        id: "settings_toggles_card".to_owned(),
                        title: None,
                        panel_style: PanelStyle::SectionCard,
                        nine_slice: true,
                        close_button: Some(false),
                        skin: None,
                        bubble_tail: BubbleTail::None,
                        layout: LayoutProps {
                            width: SizeSpec::Fill,
                            height: SizeSpec::Fill,
                            padding: Edges::symmetric(16.0, 20.0),
                            gap: 12.0,
                            align: Align::Stretch,
                            ..LayoutProps::default()
                        },
                        children: right_children,
                    },
                ],
            }];
            LayoutCandidate {
                variant_index: 0,
                strategy_id: "grouped_two_column_settings",
                strategy_name_zh: "双组清爽表单构图",
                rationale: "左滑条调节卡 + 右开关列表卡，大留白、细分隔线与零重阴影，高度契合商业游戏设置界面。".to_owned(),
                spec: wrap_root_shell(brief, style, body),
            }
        }
        1 => {
            // Variant 1: Single Clean Focused Form Column with Top Status Banner
            let mut form_rows = vec![UINode::Divider {
                id: "set_v1_audio".to_owned(),
                title: Some("音量与画面".to_owned()),
                layout: LayoutProps {
                    width: SizeSpec::Fill,
                    height: SizeSpec::Fixed(24.0),
                    ..LayoutProps::default()
                },
            }];
            form_rows.extend(sliders.into_iter().take(2));
            form_rows.push(UINode::Divider {
                id: "set_v1_exp".to_owned(),
                title: Some("功能偏好".to_owned()),
                layout: LayoutProps {
                    width: SizeSpec::Fill,
                    height: SizeSpec::Fixed(24.0),
                    ..LayoutProps::default()
                },
            });
            form_rows.extend(toggles.into_iter().take(3));

            let body = vec![UINode::Panel {
                id: "settings_single_sheet".to_owned(),
                title: None,
                panel_style: PanelStyle::SectionCard,
                nine_slice: true,
                close_button: Some(false),
                skin: None,
                bubble_tail: BubbleTail::None,
                layout: LayoutProps {
                    width: SizeSpec::Fill,
                    height: SizeSpec::Fill,
                    padding: Edges::symmetric(16.0, 28.0),
                    gap: 10.0,
                    align: Align::Stretch,
                    ..LayoutProps::default()
                },
                children: form_rows,
            }];
            LayoutCandidate {
                variant_index: 1,
                strategy_id: "single_column_clean_form",
                strategy_name_zh: "单栏居中专注表单",
                rationale: "单张清爽表单卡片垂直贯通，消除视觉跳转，适合快速浏览与单手触控设置。".to_owned(),
                spec: wrap_root_shell(brief, style, body),
            }
        }
        _ => {
            // Variant 2: Top Quality Profile Banner + Compact Side-by-Side Sliders & Toggles
            let body = vec![
                UINode::Panel {
                    id: "set_profile_banner".to_owned(),
                    title: None,
                    panel_style: PanelStyle::HeroBanner,
                    nine_slice: true,
                    close_button: Some(false),
                    skin: None,
                    bubble_tail: BubbleTail::None,
                    layout: LayoutProps {
                        width: SizeSpec::Fill,
                        height: SizeSpec::Fixed(74.0),
                        padding: Edges::symmetric(12.0, 18.0),
                        gap: 4.0,
                        align: Align::Stretch,
                        ..LayoutProps::default()
                    },
                    children: vec![
                        UINode::Row {
                            id: "set_ban_row".to_owned(),
                            skin: None,
                            layout: LayoutProps {
                                width: SizeSpec::Fill,
                                height: SizeSpec::Fixed(26.0),
                                align: Align::Center,
                                justify: Justify::SpaceBetween,
                                ..LayoutProps::default()
                            },
                            children: vec![
                                UINode::Label {
                                    id: "set_ban_lbl".to_owned(),
                                    text: "当前性能预设：国风极清 · 120 FPS".to_owned(),
                                    role: LabelRole::Subtitle,
                                    align: TextAlign::Left,
                                    color_override: None,
                                    layout: LayoutProps::default(),
                                },
                                UINode::Badge {
                                    id: "set_sync_badge".to_owned(),
                                    text: "云端已同步".to_owned(),
                                    accent: Some(style.palette.success),
                                    layout: LayoutProps {
                                        width: SizeSpec::Fixed(96.0),
                                        height: SizeSpec::Fixed(24.0),
                                        ..LayoutProps::default()
                                    },
                                },
                            ],
                        },
                        UINode::Label {
                            id: "set_ban_sub".to_owned(),
                            text: brief.subtitle.clone().unwrap_or_default(),
                            role: LabelRole::Caption,
                            align: TextAlign::Left,
                            color_override: None,
                            layout: LayoutProps {
                                width: SizeSpec::Fill,
                                height: SizeSpec::Fixed(18.0),
                                ..LayoutProps::default()
                            },
                        },
                    ],
                },
                UINode::Row {
                    id: "set_v2_split".to_owned(),
                    skin: None,
                    layout: LayoutProps {
                        width: SizeSpec::Fill,
                        height: SizeSpec::Fill,
                        gap: 16.0,
                        align: Align::Stretch,
                        ..LayoutProps::default()
                    },
                    children: vec![
                        UINode::Panel {
                            id: "set_v2_left".to_owned(),
                            title: None,
                            panel_style: PanelStyle::SectionCard,
                            nine_slice: true,
                            close_button: Some(false),
                            skin: None,
                            bubble_tail: BubbleTail::None,
                            layout: LayoutProps {
                                width: SizeSpec::Fixed(370.0),
                                height: SizeSpec::Fill,
                                padding: Edges::symmetric(14.0, 18.0),
                                gap: 12.0,
                                align: Align::Stretch,
                                ..LayoutProps::default()
                            },
                            children: sliders,
                        },
                        UINode::Panel {
                            id: "set_v2_right".to_owned(),
                            title: None,
                            panel_style: PanelStyle::SectionCard,
                            nine_slice: true,
                            close_button: Some(false),
                            skin: None,
                            bubble_tail: BubbleTail::None,
                            layout: LayoutProps {
                                width: SizeSpec::Fill,
                                height: SizeSpec::Fill,
                                padding: Edges::symmetric(14.0, 18.0),
                                gap: 10.0,
                                align: Align::Stretch,
                                ..LayoutProps::default()
                            },
                            children: toggles,
                        },
                    ],
                },
            ];
            LayoutCandidate {
                variant_index: 2,
                strategy_id: "profile_banner_settings",
                strategy_name_zh: "顶部预设横幅双栏设置",
                rationale: "顶部画质预设与云同步状态横幅 + 下方滑条/开关双栏卡片，兼顾状态反馈与精细调节。".to_owned(),
                spec: wrap_root_shell(brief, style, body),
            }
        }
    }
}
