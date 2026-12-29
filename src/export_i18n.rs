//! Only replace fixed phrases in bundled templates. Never interpolate translated
//! labels into a user's script, project JSON, data files or printf formats.
use crate::i18n::{self, Language, tr};

fn labels() -> Vec<(&'static str, &'static str)> {
    let mut rows = vec![
        (
            "设备未提供 WebGL，无法运行 3D 游戏",
            tr("设备未提供 WebGL，无法运行 3D 游戏", "3D requires WebGL"),
        ),
        ("此版本不支持 WebGL 画布", tr("此版本不支持 WebGL 画布", "WebGL unavailable")),
        ("此设备无法启动 WebGL", tr("此设备无法启动 WebGL", "WebGL unavailable")),
        ("选择技能，击破所有敌人", tr("选择技能，击破所有敌人", "Choose a skill to defeat all enemies")),
        ("此设备需要较小的网格", tr("此设备需要较小的网格", "Reduce mesh complexity")),
        ("WebGL 绘制失败", tr("WebGL 绘制失败", "WebGL rendering failed")),
        ("请精简模型网格", tr("请精简模型网格", "Reduce mesh complexity")),
        ("正在加载游戏", tr("正在加载游戏", "Loading game")),
        ("游戏加载失败", tr("游戏加载失败", "Game failed to load")),
        ("点击再玩一局", tr("点击再玩一局", "Tap to play again")),
        ("推到目标点", tr("推到目标点", "onto targets")),
        ("敌方下击", tr("敌方下击", "Next hit")),
        ("战斗胜利", tr("战斗胜利", "Victory")),
        ("防线失守", tr("防线失守", "Defeat")),
        ("再战一局", tr("再战一局", "Play again")),
        ("重新开始", tr("重新开始", "Restart")),
        ("拖动旋转", tr("拖动旋转", "Drag to rotate")),
        ("目标达成", tr("目标达成", "Objective complete")),
        ("挑战结束", tr("挑战结束", "Game over")),
        ("无法读取", tr("无法读取", "Cannot read")),
        ("上一件", tr("上一件", "Previous")),
        ("下一件", tr("下一件", "Next")),
        ("充能", tr("充能", "Charge")),
        ("伤害", tr("伤害", "Damage")),
        ("格挡", tr("格挡", "Block")),
        ("回复", tr("回复", "Heal")),
        ("击破", tr("击破", "Destroyed")),
        ("承伤", tr("承伤", "Taken")),
        ("回合", tr("回合", "Turn")),
        ("能量", tr("能量", "Energy")),
        ("护盾", tr("护盾", "Shield")),
        ("重开", tr("重开", "Restart")),
        ("携带", tr("携带", "Carrying")),
        ("剩余", tr("剩余", "Remaining")),
        ("出口", tr("出口", "Exit")),
        ("撤销", tr("撤销", "Undo")),
        ("素材", tr("素材", "Assets")),
        ("伤", tr("伤", "D")),
        ("防", tr("防", "B")),
        ("疗", tr("疗", "H")),
        ("第", tr("第", "Wave")),
        ("把", tr("把", "Push")),
        ("步", tr("步", "Moves")),
    ];
    let chinese = matches!(i18n::resolved(), Language::Chinese | Language::Traditional);
    rows.push(("波", if chinese { "波" } else { "" }));
    rows.push((
        "个",
        if chinese { if i18n::resolved() == Language::Chinese { "个" } else { "個" } } else { " × " },
    ));
    rows
}

/// Templates are UTF-8 source. Translations must not introduce source delimiters.
pub(crate) fn template(raw: &str) -> String {
    if i18n::resolved() == Language::Chinese {
        return raw.into();
    }
    let mut out = String::with_capacity(raw.len());
    let labels = labels();
    // Some labels start with an ASCII name such as WebGL.
    let initials: Vec<_> = labels.iter().filter_map(|(src, _)| src.chars().next()).collect();
    let mut rest = raw;
    while let Some(at) = rest.find(initials.as_slice()) {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        if let Some((src, val)) = labels.iter().find(|(k, _)| rest.starts_with(k)) {
            out.push_str(&val.replace('\'', "’").replace('"', "”"));
            rest = &rest[src.len()..];
        } else {
            let ch = rest.chars().next().unwrap();
            out.push(ch);
            rest = &rest[ch.len_utf8()..];
        }
    }
    out.push_str(rest);
    out.replace("lang=\"zh-CN\"", &format!("lang=\"{}\"", i18n::resolved().code()))
}

/// Keep this order in sync with the optional label block in native/player.h.
pub(crate) fn desktop_labels() -> Vec<&'static str> {
    let rows = labels();
    [
        "第",
        "波",
        "回合",
        "能量",
        "敌方下击",
        "战斗胜利",
        "防线失守",
        "再战一局",
        "重新开始",
        "上一件",
        "下一件",
        "伤害",
        "护盾",
        "承伤",
        "伤",
        "防",
        "疗",
        "拖动旋转",
    ]
    .iter()
    .map(|key| rows.iter().find(|(src, _)| src == key).unwrap().1)
    .collect()
}
