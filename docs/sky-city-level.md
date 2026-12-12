# Windheart Sky City

客户端使用 Bevy 0.19 和 `bevy_ecs_ldtk` 0.15。关卡工程 `assets/levels/sky_city_of_winds.ldtk` 可用 LDtk 1.5.3 打开。

## 路线与操作

地图长 12,288 px，高 1,536 px，每格 32 px。12 段浮岛之间有 11 处缺口。主路最大高差和间距均为 96 px，普通跳跃即可通过。31 组高台和风井组成支路。5 盏检查点灯都设在主路，走上层经过也能激活。

- 轻点跳跃可小跳，按住可上到 128 px 的高台。离开边缘后仍有 90 ms 起跳宽限，落地前 150 ms 内的跳跃输入会被保留。
- 高台可从下方跳上。下加跳跃可穿过有下层支撑的平台。主路和救援底板不可下穿。
- 坑内救援底板位于较低一侧路面下方 160 px，中间踏板高出底板 96 px。下落靠近青色标记会抓边，短暂停留后自动翻上。向内移动或跳跃可提前上翻，向外移动或按下可松手。
- 在气流箭头内松开左右键并按住跳跃可持续上升。松手后惯性减速，随后回落。
- 32 个敌人分布于沿途和三座战斗场。进入战斗场后击败场内敌人即可开门。第三场结束后靠近终点大灯触发胜利。

## 维护关卡

在 `scripts/generate_sky_city_ldtk.py` 修改布局，运行以下命令重新生成并验证。

```bash
python3 scripts/generate_sky_city_ldtk.py
python3 scripts/generate_sky_city_ldtk.py --check
cargo test --lib sky_level_tests
```

`Gameplay` 层放置起点、检查点、抓边点、敌人、战斗门和终点。`Collision` 网格中 1 和 2 表示平台，3 表示荆棘，4 表示气流。运行时使用单关卡零偏移坐标。每排外露的连续顶边生成一个单向碰撞面，拱桥或阳台精灵挂在同一实体下，顶边和脚底接触面共用高度。

`Decor` 和 `TerrainTiles` 保留供编辑器预览，客户端跳过这两层。远景按视口等比铺满并随相机缓慢移动。平台、灯、荆棘、风向箭头与守卫的透明精灵保存在 `assets/images/levels/`，运行时无需生成工具。

## 远景原画

`assets/images/levels/windheart.png` 使用内置 imagegen 生成。原始提示词如下。

> Original 2D side-scrolling action game parallax background, extra-wide 2.5:1 panorama. A suspended, deserted cathedral city high above a sea of luminous turquoise fog at blue hour. Wind-bent cypresses, ancient needle spires, open pointed tracery, threadlike hanging chains and tiny scattered amber lamps on floating islets. Many layers of soft blue-green silhouettes receding into blue-white moonlit mist. Hand-inked and hand-painted dark fairytale with elegant sweeping shapes and delicate broken outlines, deep petrol and indigo tones. Distant scenery only. Keep middle to lower third a quiet, airy band of mid-light teal mist for legibility behind dark gameplay. Deeper blue at the bottom. Asymmetric skyline spanning the width; pale diffuse moonlight above. No foreground, floor, walkable ledges, HUD, characters, lettering or borders. Full bleed landscape artwork.
