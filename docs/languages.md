# 界面语言 · Languages

在启动页或项目菜单点地球图标旁的「语言」。应用立即切换并将选择保存在本机，选「跟随系统」可恢复自动选择。已有项目中的文字、脚本、资源名称和文件名保持原样。语言设置只影响新建示例、编辑器界面、内置的 AI 输出语言要求及之后打包时写入的播放器提示。第三方工具的返回内容和模型的实际回复可能使用其他语言。

Use **Language** on the start screen or in the project menu. Your choice is saved locally. The editor, new examples, AI output instructions and built-in labels in new exports follow it. Existing game content stays unchanged. External tools and models may return text in another language.

![OP Nova Language](screenshots/languages.png)

| 语言 · Language | 代码 · Code |
| --- | --- |
| 简体中文 | `zh-CN` |
| English | `en` |
| 繁體中文 | `zh-TW` |
| 日本語 | `ja` |
| 한국어 | `ko` |
| Français | `fr` |
| Español | `es` |
| Deutsch | `de` |
| Português | `pt` |
| Русский | `ru` |
| हिन्दी | `hi` |
| Türkçe | `tr` |
| ไทย | `th` |
| Tiếng Việt | `vi` |
| Bahasa Indonesia | `id` |
| Italiano | `it` |
| Nederlands | `nl` |
| Polski | `pl` |

## CLI / MCP

`OP_NOVA_LANG` 可以覆盖本次进程的偏好，不写回本机设置。可填上表代码、常见地区变体（例如 `pt-BR`、`fr_CA.UTF-8`）或 `system`。默认跟随系统的编辑器会根据中文书写系统和地区选择简体或繁体。没有匹配的系统语言时使用英文。CLI / MCP 未配置语言且本机没有保存偏好时使用简体中文，以兼容旧脚本。

Set `OP_NOVA_LANG` for a process without changing the saved preference. Common regional variants and `system` work too. An unsupported system locale falls back to English. With no saved preference or override, CLI and MCP use Simplified Chinese for compatibility.

```sh
OP_NOVA_LANG=ja op-nova --project ./Game gui
OP_NOVA_LANG=fr op-nova --project ./Game publish '{"op":"prepare","target":"btoy"}'
OP_NOVA_LANG=pt-BR op-nova --project ./Game mcp
```

## 维护翻译 · Maintaining translations

简体中文和英语的默认文案定义在 Rust 调用处。其余 16 份词表在 [locales](../locales) 下，随程序编译，无需联网。部分译文使用离线机器翻译起草，仍欢迎母语使用者改进措辞。请保留 `{0}`、`{1}` 等参数，可按语序调整顺序。不要翻译工具 ID、模型 ID、协议枚举或用户内容。

Simplified Chinese and English defaults live at the Rust call sites. The other 16 dictionaries are embedded at build time. Some entries were machine translated offline and would benefit from native-speaker review. Preserve numbered arguments, model IDs, protocol keys and user content.

```sh
python3 scripts/check-locales.py
cargo test --locked i18n::
cargo test --locked all_language_surfaces
```
