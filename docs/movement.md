# 角色运动与持枪动作

游戏设计中的自然语言描述可以同时包含位移、朝向和手部动作。例如“角色在前进的桥面上左右跑动，始终朝前开火”。制作后在 `plan.json` 的 `plan.game.code` 中可以查看角色调用。

脚本每帧先设置相机，然后使用同一个 ID 更新角色。引擎根据脚底世界坐标变化计算移动速度和步频，分别更新两脚的落点、摆动和膝关节，髋部和上身朝向可以不同。脚步、背包、手臂、武器和投影使用同一套三维姿态。

```js
let x = 0, clock = 0
function frame(dt, i, g) {
  clock += dt
  x += ((i.down.d ? 1 : 0) - (i.down.a ? 1 : 0)) * dt * 4
  g.camera(0, 5, 7, 0, 1, -2, 60)
  g.box(0, -0.1, 0, 15, 0.2, 50, "#445467")
  g.actor("hero", x, 0, 0, {
    height: 1.85, yaw: 0, color: "#526777",
    weapon: "rifle", fire: i.fire && clock % 0.15 < 0.045
  })
}
```

| 参数 | 含义 |
| --- | --- |
| `id` | 每个角色每帧唯一，跨帧保持不变，最多 24 个 |
| `x, y, z` | 脚底基准位置，单位米。Y 轴向上 |
| `height` | 身高，默认 1.82 米 |
| `yaw` | 绕 Y 轴的瞄准角，单位弧度，0 朝向负 Z |
| `runSpeed` | 沿角色前方的额外地面相对速度。角色已在世界中前移时留为 0。跑道向后滚动、角色 Z 坐标不变时，传入滚动速度，单位米每秒 |
| `weapon` | `none` 时自由摆臂，`rifle` 时双手持枪 |
| `fire` | 开火脉冲。每次从 false 变为 true 触发后坐，持续为 true 时保持枪口亮光 |
| `color` | 服饰主色 |

角色使用内置人形模型。命中、伤害、碰撞和关卡进度由游戏脚本决定。旧项目里的单张图片仍按原脚本绘制。要升级这类项目，在保留原有输入和碰撞逻辑的情况下用 `g.actor` 替换人物贴图绘制，并移除重复的枪口特效。

## Character motion

Use a stable actor ID and pass the base position at the feet in metres. The built-in 3D character plants each foot relative to the floor and bends its legs as it moves. Yaw controls aim independently from travel. For a treadmill-style runner set `runSpeed` to the scrolling ground speed. Leave it at zero if the character already moves through the world. Set `weapon` to `rifle` and pulse `fire` once per shot. Project code owns movement, hit detection, damage and scoring. Existing image-only characters still need an explicit migration to the actor API.
