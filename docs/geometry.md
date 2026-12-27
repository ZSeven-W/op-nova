# 3D 形状与指针选点 · Geometry and picking

在项目的 `game.code` 中定义 `frame(dt, i, g)`。例如，下面的白色小球标出鼠标或手指在地面上的位置。

The white marker follows the pointer on the floor. Use the same logical screen coordinates for mouse and touch input.

```js
function frame(dt, i, g) {
    g.gradient(0, 0, g.width, g.height, "#11122f", "#7597d2");
    g.camera(6, 6, 11, 0, 0.6, 0, 44);
    g.light(-0.75, 1, 0.6, 0.49, "#8b9cd0", 35);
    g.box(0, -0.25, 0, 12, 0.5, 9, "#8689ba");
    g.cylinder(-2.8, 1, 0, 1.15, 2, "#30eacc");
    g.cone(0, 1.5, 0, 1.1, 3, "#d788ff");
    g.ring3d(2.9, 0.5, 0, 1.25, 1, "#ffac44");

    const hit = g.unprojectY(i.mx, i.my, 0);
    if (hit) g.sphere(hit.x, 0.15, hit.z, 0.15, "#ffffff");
    g.strokeRect(72, 62, 282, 62, "#eff2ff", 13, 4);
    g.text("OP NOVA    /    0.3.1", 213, 93, 23, "#ffffff", "center");
}
```

![WebGL2 运行画面 · WebGL2 preview](screenshots/geometry-web.png)

| API | 参数与返回值 · Parameters and results |
| --- | --- |
| `g.cylinder`, `g.cone`, `g.ring3d` | `(x, y, z, radius, height, color, yaw=0, pitch=0, roll=0)`。以中心定位，默认沿 Y 轴，旋转为弧度。圆环内径为外径的 78%。Centered on the Y axis. Angles are in radians. The ring’s inner radius is 78% of its outer radius. |
| `g.ortho` | `(eyeX,eyeY,eyeZ,targetX,targetY,targetZ,height=12)`。正交镜头的高度是可见世界的垂直跨度，单位为米。画面宽度随宽高比变化，适合俯视游戏。Orthographic view with a vertical span in world units. Call before projecting or picking. |
| `g.sweepCircle` | `(x,y,dx,dy,r,cx,cy,cr)`。两个圆在本帧起点的位置及半径，`dx,dy` 为第一个圆相对第二个圆的位移。初始重叠返回 0，未接触返回 `null`。Earliest hit fraction in [0,1] over a relative displacement. Test with `!== null`. |
| `g.param` | `(id,fallback=0)`。读取[项目玩法参数](first-game.md)。Reads an authored integer or the fallback if no such ID exists. |
| `g.unprojectY` | `(sx, sy, planeY=0)`。先设置相机。返回水平面交点 `{x,z}`，没有相机、视线平行或交点不在前方时返回 `null`。Call after setting the camera. Returns the forward intersection with a horizontal plane or `null`. It does not test scene objects. |
| `g.strokeRect` | `(x, y, width, height, color, cornerRadius=0, lineWidth=2)`。以左上角定位，只描边。Draws an outline from the top-left corner without filling the interior. |

WebGL2 可用时，场景使用 1024 × 1024 深度贴图和 3 × 3 采样的方向光阴影。WebGL1 仍支持这些形状和指针选点，超过 65,535 个顶点的网格需要 `OES_element_index_uint`。WebGL2 原生支持 32 位索引。

On supported WebGL2 hosts the renderer uses a 1024 × 1024 shadow map and a 3 × 3 PCF filter. WebGL1 uses basic lighting. For large meshes, only WebGL1 requires the 32-bit element index extension.
