# 导入 Godot 4.x 工程 · Importing Godot 4.x Projects

OP Nova 提供内置 Godot 4.x 工程与场景导入器，可直接读取 `project.godot`、`.tscn` / `.tres` 场景与资源文件，将 2D / 3D 场景树、变换、PBR 材质、模型、物理体、灯光、相机与音频转换为可立即试玩与导出（桌面 / Web / 微信小游戏）的 OP Nova 项目。

---

## 使用方式

### 1. 命令行导入（CLI）

```sh
# 自动读取 project.godot 中的主场景
op-nova --project ./migrated-game import-godot /path/to/godot-project

# 或指定某个子场景（支持 res:// 相对路径）
op-nova --project ./migrated-game import-godot /path/to/godot-project --scene res://scenes/level_01.tscn

# 导入完成后直接本地试玩或打包 Web / 微信小游戏
op-nova --project ./migrated-game play
op-nova --project ./migrated-game package '{"target":"web"}'
```

### 2. MCP 自动识别（Agent 工作流）

调用现有 MCP `import` 工具并传入包含 `project.godot` 的目录路径或 `.tscn` 文件路径时，引擎会自动识别并执行 Godot 工程导入，无需额外配置工具清单（仍保持 16 个 MCP 工具契约）。

---

## 支持转换的内容

| Godot 4.x 资产 / 节点 | OP Nova 转换结果 |
| --- | --- |
| `project.godot` | 项目标题、主场景路径、横竖屏窗口尺寸 |
| `Node3D` / `Node2D` 层级与 `Transform3D` / `Transform2D` | 展平为世界坐标、缩放与欧拉角，生成场景数据与渲染循环 |
| `MeshInstance3D`（`BoxMesh`、`SphereMesh`、`CylinderMesh`、`CapsuleMesh`、`PlaneMesh`、外部 `.glb`/`.gltf`） | 转换为 `g.box` / `g.sphere` / `g.cylinder` / `g.model`，并复制绑定外部模型（保留贴图、PBR 与骨骼） |
| `StandardMaterial3D` | 映射 `albedo_color`、`metallic`、`roughness`、`emission` 等到 `g.material` |
| `Camera3D`、`DirectionalLight3D`、`WorldEnvironment` | 映射为 `g.camera` / `g.ortho` 与 `g.light`（光照、环境光与雾效） |
| `Sprite2D`、`ColorRect` | 导入 `.png`/`.jpg`/`.webp` 并映射为 `g.sprite` / `g.rect` |
| `RigidBody2D` / `StaticBody2D` / `CharacterBody2D` / `RigidBody3D` / `StaticBody3D` / `CharacterBody3D` + `CollisionShape*` | 映射为 `g.phys2d.body` / `g.phys3d.body` 注册代码 |
| `AudioStreamPlayer*` + `.wav` | 导入项目音频并生成 `g.sfx` / `g.bgm` 提示 |

---

## 迁移报告 (`godot-migration-report.json`)

每次导入都会在目标项目根目录写出 `godot-migration-report.json`，包含：

- 成功转换的节点统计、外部资源绑定表与导入文件列表；
- 扫描到的 `.gd`（GDScript）脚本清单，以及常用 API（如 `_physics_process`、`move_and_slide`、`Input.is_action_pressed`、`AudioStreamPlayer`、`NavigationAgent`）到 OP Nova JS（`frame(dt, i, g)`、`g.phys2d`/`g.phys3d`、`i.down`、`g.sfx`、`g.nav`）的对照迁移提示；
- 未自动转换的节点类型或插件清单，方便创作者或 AI 助手继续补齐业务逻辑。

> **已知边界**：导入器聚焦场景、美术资产、材质、物理体与基础运行骨架的保真迁移；不会自动把任意复杂 GDScript / C# 业务代码或第三方 C++ GDExtension 转译成等价 JS，相关脚本仍需结合迁移报告由创作者或 AI 助手改写。
