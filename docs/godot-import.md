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
| `RigidBody2D` / `StaticBody2D` / `CharacterBody2D` / `RigidBody3D` / `StaticBody3D` / `CharacterBody3D` + `CollisionShape*`（含 `ConcavePolygonShape3D`） | 映射为 `g.phys2d.body` / `g.phys3d.body` 注册代码；`ConcavePolygonShape3D` 的 `PackedVector3Array` 直接导入为 BVH 加速的 `shape: "trimesh"` 碰撞体 |
| `AudioStreamPlayer*` + `.wav` | 导入项目音频并生成 `g.sfx` / `g.bgm` 提示 |
| `.gd`（GDScript 脚本） | 内置缩进感知 GDScript → OP Nova ES2020 JS 自动转译器，自动转换 `@export var`、`var`/`const`、`_ready`/`_process`/`_physics_process`、`if/elif/else`、`for ... in range(...)`、`Input.is_action_*` / `get_axis`、`move_and_slide()`、`Vector2`/`Vector3`、常用数学函数与 `$Audio.play()`，输出至 `godot-transpiled/*.js` |

---

## 迁移报告 (`godot-migration-report.json`)

每次导入都会在目标项目根目录写出 `godot-migration-report.json`，包含：

- 成功转换的节点统计、外部资源绑定表与导入文件列表；
- 自动转译生成的 `godot-transpiled/*.js` 清单、转译统计（行数、覆盖率与需人工复核的复杂特性注释），以及常用 Godot API 到 OP Nova JS 的对照提示；
- 未自动转换的节点类型或插件清单，方便创作者或 AI 助手继续补齐业务逻辑。

> **已知边界**：内置 GDScript 转译器可自动处理常见玩法/控制/物理/音频脚本，并在未覆盖的高级 Godot 特性（如复杂信号链、自定义 C# 脚本或第三方 C++ GDExtension）处保留清晰的迁移注释与报告，交由创作者或 AI 助手精准补齐。
