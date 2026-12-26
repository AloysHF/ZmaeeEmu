# Game Compatibility

The Windows x64 release build registered an event handler for
**all 164 packages**. Of those, **139** finished all four baseline runs
with zero failed guest calls. That includes **24** that showed only a solid
colour. The tests cover 157 main applications and 7 packages under `theme/`,
including utilities and platform components.

[Application list](#application-list) · [Baseline runs](#baseline-runs) ·
[Reproduce the captures](#reproducing-the-batch-runs) ·
[Directional checks](#directional-checks) ·
[Touch and drag](#touch-and-drag-verification) · [Limitations](#known-limitations)

## How to read the results

Each package has one status. Select a status to jump to its first entry.

- **[Gameplay](#gameplay) (7)** — Paired runs verify an in-game action such as steering or revealing a tile.
- **[Input response](#input-response) (93)** — Input changes a menu, prompt or scene. In-game control remains unverified.
- **[Display only](#display-only) (15)** — Some detail appears, but input has no confirmed effect.
- **[Single colour](#single-colour) (24)** — All four final frames are solid white or black.
- **[Call failures](#call-failures) (25)** — At least one guest call failed. This takes priority over visible progress.

A successful call can still use an unimplemented service or produce incorrect
graphics. Full playthroughs and online services are untested.

## Application list

**Failed calls** shows counts in Idle / Control / Keys / Extended order.
A single `0` means zero failures in all four runs. **Display** gives the
output size in pixels. Application names come from the package headers.

Select any of the 122 thumbnails for the full frame. The label identifies
the replay. **Soft** uses the left soft key to pass sound prompts. **Splash**
captures frame 10 before the login form appears. A dash marks a solid frame.
Two other captures are marked **Withheld**.

| Application | Status | Package | Version | Display | Failed calls | Screenshot | Observation |
| --- | --- | --- | ---: | --- | --- | --- | --- |
| <a name="gameplay"></a>雷霆战机 | Gameplay | `00000409.app` | 29 | 240×320 | 0 | [<img src="images/catalog/00000409.png" width="120" alt="雷霆战机 (Keys)">](images/catalog/00000409.png)<br>Keys | Two OK presses start flight. Dragging moves the red plane up and right. |
| 落井下石 | Gameplay | `0000042f.app` | 17 | 240×320 | 0 | [<img src="images/catalog/0000042f.png" width="120" alt="落井下石 (Keys)">](images/catalog/0000042f.png)<br>Keys | Left rolls the block off the platform. Right leaves it on the path. |
| 贪吃蛇 | Gameplay | `0000044f.app` | 13 | 240×320 | 0 | [<img src="images/catalog/0000044f.png" width="120" alt="贪吃蛇 (Keys)">](images/catalog/0000044f.png)<br>Keys | Left and Right steer the snake along different paths on the grid. |
| 翻图识记 | Gameplay | `00000464.app` | 23 | 240×320 | 0 | [<img src="images/catalog/00000464.png" width="120" alt="翻图识记 (Keys)">](images/catalog/00000464.png)<br>Keys | Direction keys move the selection. OK reveals a second card and increases the move count. |
| 一笔翻块 | Gameplay | `00000485.app` | 12 | 240×320 | 0 | [<img src="images/catalog/00000485.png" width="120" alt="一笔翻块 (Keys)">](images/catalog/00000485.png)<br>Keys | Direction keys move the cursor. OK changes a tile and increments the step count. The tile is striped. |
| 炸弹小子 | Gameplay | `00000489.app` | 16 | 240×320 | 0 | [<img src="images/catalog/00000489.png" width="120" alt="炸弹小子 (Keys)">](images/catalog/00000489.png)<br>Keys | Opposite directions move the character onto different tiles and change the board. |
| 经典扫雷 | Gameplay | `000004a6.app` | 12 | 240×320 | 0 | [<img src="images/catalog/000004a6.png" width="120" alt="经典扫雷 (Extended)">](images/catalog/000004a6.png)<br>Extended | The cursor wraps at the edge. OK reveals numbered cells. Some icons are corrupted. |
| <a name="input-response"></a>炸弹人 | Input response | `000003ee.app` | 14 | 240×320 | 0 | [<img src="images/catalog/000003ee.png" width="120" alt="炸弹人 (Keys)">](images/catalog/000003ee.png)<br>Keys | Start menu advances to a timed maze with bombs, enemies and a score display. |
| 英语口语 | Input response | `000003f6.app` | 14 | 240×320 | 0 | [<img src="images/catalog/000003f6.png" width="120" alt="英语口语 (Keys)">](images/catalog/000003f6.png)<br>Keys | Second phrase appears. Extended switches the phrase to Chinese. |
| 四级单词 | Input response | `000003f7.app` | 14 | 240×320 | 0 | [<img src="images/catalog/000003f7.png" width="120" alt="四级单词 (Keys)">](images/catalog/000003f7.png)<br>Keys | The word index advances. Extended shows the English term and phonetics. |
| 猛男下楼 | Input response | `000003f8.app` | 26 | 240×320 | 0 | [<img src="images/catalog/000003f8.png" width="120" alt="猛男下楼 (Keys)">](images/catalog/000003f8.png)<br>Keys | New game opens the platform stage with hearts and a falling character. |
| 称骨预测 | Input response | `000003f9.app` | 20 | 240×320 | 0 | [<img src="images/catalog/000003f9.png" width="120" alt="称骨预测 (Keys)">](images/catalog/000003f9.png)<br>Keys | Birth-date form advances to a result page. Extended shows a network confirmation. |
| 沙滩战车 | Input response | `000003ff.app` | 13 | 240×320 | 0 | [<img src="images/catalog/000003ff.png" width="120" alt="沙滩战车 (Extended)">](images/catalog/000003ff.png)<br>Extended | OK starts Level 1. Extended shows the vehicle firing on the beach. Steering remains unverified. |
| QQ跑车 | Input response | `00000400.app` | 17 | 240×320 | 0 | [<img src="images/catalog/00000400.png" width="120" alt="QQ跑车 (Keys)">](images/catalog/00000400.png)<br>Keys | Title advances to a side-scrolling course with a status bar. |
| 丛林冒险 | Input response | `00000403.app` | 14 | 240×320 | 0 | [<img src="images/catalog/00000403.png" width="120" alt="丛林冒险 (Keys)">](images/catalog/00000403.png)<br>Keys | Start menu advances to a forest scene with a character and collectibles. |
| 经典方块 | Input response | `0000040e.app` | 16 | 240×320 | 0 | [<img src="images/catalog/0000040e.png" width="120" alt="经典方块 (Keys)">](images/catalog/0000040e.png)<br>Keys | Menu opens the board. The falling piece changes orientation in Extended. |
| 天空合金 | Input response | `0000040f.app` | 18 | 240×320 | 0 | [<img src="images/catalog/0000040f.png" width="120" alt="天空合金 (Keys)">](images/catalog/0000040f.png)<br>Keys | Title advances to scrolling aircraft and projectiles with a score bar. |
| 英语词典 | Input response | `00000410.app` | 16 | 240×320 | 0 | [<img src="images/catalog/00000410.png" width="120" alt="英语词典 (Keys)">](images/catalog/00000410.png)<br>Keys | Search opens the word list and a definition pane. |
| 手机V信 | Input response | `00000413.app` | 41 | 240×320 | 0 | [<img src="images/catalog/00000413.png" width="120" alt="手机V信 (Keys)">](images/catalog/00000413.png)<br>Keys | Down moves focus from the account field to the password field. |
| 合金弹头 | Input response | `00000414.app` | 16 | 240×320 | 0 | [<img src="images/catalog/00000414.png" width="120" alt="合金弹头 (Extended)">](images/catalog/00000414.png)<br>Extended | Briefing advances to a beach firefight with a timer. |
| 生活窍门 | Input response | `00000416.app` | 11 | 240×320 | 0 | [<img src="images/catalog/00000416.png" width="120" alt="生活窍门 (Keys)">](images/catalog/00000416.png)<br>Keys | Category opens a list of cleaning tips, then an article. |
| 居家情感 | Input response | `00000417.app` | 11 | 240×320 | 0 | [<img src="images/catalog/00000417.png" width="120" alt="居家情感 (Keys)">](images/catalog/00000417.png)<br>Keys | Topic menu opens a list and then a text page. |
| 君临天下 | Input response | `0000041c.app` | 24 | 240×320 | 0 | [<img src="images/catalog/0000041c.png" width="120" alt="君临天下 (Keys)">](images/catalog/0000041c.png)<br>Keys | Start opens the story on black. More lines appear in Extended. |
| 连连岛 | Input response | `00000420.app` | 15 | 176×220 | 0 | [<img src="images/catalog/00000420.png" width="120" alt="连连岛 (Keys)">](images/catalog/00000420.png)<br>Keys | Menu reaches a purchase confirmation. No transaction verified. |
| 烟花物语 | Input response | `00000422.app` | 12 | 176×220 | 0 | [<img src="images/catalog/00000422.png" width="120" alt="烟花物语 (Keys)">](images/catalog/00000422.png)<br>Keys | Story appears over a night sky with cramped text. |
| 三国志 | Input response | `00000423.app` | 14 | 240×320 | 0 | [<img src="images/catalog/00000423.png" width="120" alt="三国志 (Keys)">](images/catalog/00000423.png)<br>Keys | Start opens a duel. Health bars and score appear. |
| 爆火危机 | Input response | `00000426.app` | 15 | 240×320 | 0 | [<img src="images/catalog/00000426.png" width="120" alt="爆火危机 (Keys)">](images/catalog/00000426.png)<br>Keys | Start opens a space battle. Extended reaches an ammunition prompt. |
| 铁甲战魂 | Input response | `00000428.app` | 19 | 240×320 | 0 | [<img src="images/catalog/00000428.png" width="120" alt="铁甲战魂 (Keys)">](images/catalog/00000428.png)<br>Keys | Title advances to tanks and obstacles on a top-down map. |
| 夺命天涯 | Input response | `0000042a.app` | 16 | 240×320 | 0 | [<img src="images/catalog/0000042a.png" width="120" alt="夺命天涯 (Keys)">](images/catalog/0000042a.png)<br>Keys | Start opens an illustrated prologue. Dialogue advances. |
| 才子佳人 | Input response | `0000042b.app` | 16 | 240×320 | 0 | [<img src="images/catalog/0000042b.png" width="120" alt="才子佳人 (Extended)">](images/catalog/0000042b.png)<br>Extended | Start opens an indoor scene. A character dialogue follows. |
| 龙战千里 | Input response | `0000042d.app` | 15 | 240×320 | 0 | [<img src="images/catalog/0000042d.png" width="120" alt="龙战千里 (Keys)">](images/catalog/0000042d.png)<br>Keys | Start opens dense story text over a red background. |
| 魔兽战役 | Input response | `00000431.app` | 16 | 240×320 | 0 | [<img src="images/catalog/00000431.png" width="120" alt="魔兽战役 (Keys)">](images/catalog/00000431.png)<br>Keys | Start opens a battlefield tutorial. The instruction changes in Extended. |
| 夺宝奇蛙 | Input response | `00000433.app` | 19 | 240×320 | 0 | [<img src="images/catalog/00000433.png" width="120" alt="夺宝奇蛙 (Keys)">](images/catalog/00000433.png)<br>Keys | Start opens a castle wall with a frog, chest and timer. |
| 反恐风暴 | Input response | `00000434.app` | 20 | 240×320 | 0 | [<img src="images/catalog/00000434.png" width="120" alt="反恐风暴 (Keys)">](images/catalog/00000434.png)<br>Keys | Start opens the helicopter battle over a desert town. |
| 虎将赵云 | Input response | `00000438.app` | 17 | 240×320 | 0 | [<img src="images/catalog/00000438.png" width="120" alt="虎将赵云 (Extended)">](images/catalog/00000438.png)<br>Extended | The introduction advances to combat with enemies and a health bar. |
| 恶魔大陆 | Input response | `00000439.app` | 18 | 240×320 | 0 | [<img src="images/catalog/00000439.png" width="120" alt="恶魔大陆 (Extended)">](images/catalog/00000439.png)<br>Extended | Map selection advances to a side-scrolling battle with projectiles. |
| 开心农场 | Input response | `0000043d.app` | 23 | 240×320 | 0 | [<img src="images/catalog/0000043d.png" width="120" alt="开心农场 (Keys)">](images/catalog/0000043d.png)<br>Keys | Start opens the farm, plots and tool selector. |
| 恶魔城 | Input response | `0000043f.app` | 14 | 240×320 | 0 | [<img src="images/catalog/0000043f.png" width="120" alt="恶魔城 (Extended)">](images/catalog/0000043f.png)<br>Extended | Start opens the castle. Extended reaches a dialogue with a guard. |
| 古墓寻秦 | Input response | `00000441.app` | 15 | 240×320 | 0 | [<img src="images/catalog/00000441.png" width="120" alt="古墓寻秦 (Keys)">](images/catalog/00000441.png)<br>Keys | Title advances to the tomb with the character, monument and status bars. |
| 驱蚊大师 | Input response | `00000442.app` | 17 | 240×320 | 0 | [<img src="images/catalog/00000442.png" width="120" alt="驱蚊大师 (Keys)">](images/catalog/00000442.png)<br>Keys | Timer selection opens a countdown in Extended. |
| 手机微博 | Input response | `00000446.app` | 43 | 240×320 | 0 | [<img src="images/catalog/00000446.png" width="120" alt="手机微博 (Keys)">](images/catalog/00000446.png)<br>Keys | Account menu opens the sign-in form. |
| 咆哮地主 | Input response | `00000448.app` | 20 | 240×320 | 0 | [<img src="images/catalog/00000448.png" width="120" alt="咆哮地主 (Extended)">](images/catalog/00000448.png)<br>Extended | Cards appear along the bottom of a black screen, then a story prompt. |
| 水浒英杰 | Input response | `00000449.app` | 14 | 240×320 | 0 | [<img src="images/catalog/00000449.png" width="120" alt="水浒英杰 (Keys)">](images/catalog/00000449.png)<br>Keys | Start opens a village map with a resource bar. |
| 劲舞团 | Input response | `0000044a.app` | 17 | 240×320 | 0 | [<img src="images/catalog/0000044a.png" width="120" alt="劲舞团 (Extended)">](images/catalog/0000044a.png)<br>Extended | Song and difficulty selection advance to the dance stage. |
| 魔法少女 | Input response | `0000044c.app` | 16 | 240×320 | 0 | [<img src="images/catalog/0000044c.png" width="120" alt="魔法少女 (Extended)">](images/catalog/0000044c.png)<br>Extended | Map prompt advances to a vertical shooter. |
| 喜羊羊 | Input response | `0000044d.app` | 15 | 240×320 | 0 | [<img src="images/catalog/0000044d.png" width="120" alt="喜羊羊 (Keys)">](images/catalog/0000044d.png)<br>Keys | Platform scene opens. Left and Right change the character's facing direction. |
| 家庭药箱 | Input response | `00000453.app` | 24 | 240×320 | 0 | [<img src="images/catalog/00000453.png" width="120" alt="家庭药箱 (Keys)">](images/catalog/00000453.png)<br>Keys | Category opens a medicine list, then an entry with details. |
| 珠联璧合 | Input response | `00000454.app` | 15 | 240×320 | 0 | [<img src="images/catalog/00000454.png" width="120" alt="珠联璧合 (Keys)">](images/catalog/00000454.png)<br>Keys | Menu opens the marble track with coloured balls and a launcher. |
| 富满天下 | Input response | `0000045a.app` | 18 | 240×320 | 0 | [<img src="images/catalog/0000045a.png" width="120" alt="富满天下 (Keys)">](images/catalog/0000045a.png)<br>Keys | Menu advances to a portrait and an introduction. |
| 色觉检查 | Input response | `0000045f.app` | 16 | 240×320 | 0 | [<img src="images/catalog/0000045f.png" width="120" alt="色觉检查 (Keys)">](images/catalog/0000045f.png)<br>Keys | Start opens a colour plate. Selection changes in Extended. |
| 蛋大冒险 | Input response | `00000460.app` | 27 | 240×320 | 0 | [<img src="images/catalog/00000460.png" width="120" alt="蛋大冒险 (Keys)">](images/catalog/00000460.png)<br>Keys | Start opens the countdown. Extended reaches an item prompt. |
| 守卫家园 | Input response | `00000461.app` | 16 | 240×320 | 0 | [<img src="images/catalog/00000461.png" width="120" alt="守卫家园 (Keys)">](images/catalog/00000461.png)<br>Keys | Start opens a defence stage. Enemies appear in Extended. |
| 三国情仇 | Input response | `00000462.app` | 17 | 240×320 | 0 | [<img src="images/catalog/00000462.png" width="120" alt="三国情仇 (Keys)">](images/catalog/00000462.png)<br>Keys | Opening menu advances to a snowy road with a wait indicator. |
| 华容道 | Input response | `00000463.app` | 13 | 240×320 | 0 | [<img src="images/catalog/00000463.png" width="120" alt="华容道 (Keys)">](images/catalog/00000463.png)<br>Keys | Start opens the burning ships sequence. Dialogue advances. |
| 辞虎迎兔 | Input response | `00000465.app` | 15 | 240×320 | 0 | [<img src="images/catalog/00000465.png" width="120" alt="辞虎迎兔 (Keys)">](images/catalog/00000465.png)<br>Keys | Snow stage opens. Left and Right change the rabbit sprite. |
| 大逃亡 | Input response | `00000466.app` | 15 | 240×320 | 0 | [<img src="images/catalog/00000466.png" width="120" alt="大逃亡 (Extended)">](images/catalog/00000466.png)<br>Extended | Map selection advances to a grid with a highlighted character. |
| 非诚勿扰 | Input response | `00000469.app` | 17 | 240×320 | 0 | [<img src="images/catalog/00000469.png" width="120" alt="非诚勿扰 (Keys)">](images/catalog/00000469.png)<br>Keys | Down changes the selected call-filter option. |
| 滚动字幕 | Input response | `00000471.app` | 11 | 240×320 | 0 | [<img src="images/catalog/00000471.png" width="120" alt="滚动字幕 (Keys)">](images/catalog/00000471.png)<br>Keys | Down moves the highlight to the text option. The marquee scrolls. |
| 数独挑战 | Input response | `00000474.app` | 14 | 240×320 | 0 | [<img src="images/catalog/00000474.png" width="120" alt="数独挑战 (Extended)">](images/catalog/00000474.png)<br>Extended | Instructions give way to a populated Sudoku grid. |
| 农夫接蛋 | Input response | `00000476.app` | 12 | 240×320 | 0 | [<img src="images/catalog/00000476.png" width="120" alt="农夫接蛋 (Keys)">](images/catalog/00000476.png)<br>Keys | Start opens the egg-catching stage. Extended reaches a purchase prompt. |
| 黄金矿工 | Input response | `00000477.app` | 19 | 240×320 | 0 | [<img src="images/catalog/00000477.png" width="120" alt="黄金矿工 (Keys)">](images/catalog/00000477.png)<br>Keys | Menu opens the mining field. The display is sideways. |
| 扔纸团 | Input response | `00000478.app` | 15 | 240×320 | 0 | [<img src="images/catalog/00000478.png" width="120" alt="扔纸团 (Keys)">](images/catalog/00000478.png)<br>Keys | Start opens an office with a wind indicator and a distorted bin. |
| 笨驴跳跃 | Input response | `0000047c.app` | 16 | 240×400 | 0 | [<img src="images/catalog/0000047c.png" width="120" alt="笨驴跳跃 (Keys)">](images/catalog/0000047c.png)<br>Keys | Stage opens with repeated, overlapping platform graphics. |
| 丛林射手 | Input response | `0000047d.app` | 26 | 240×320 | 0 | [<img src="images/catalog/0000047d.png" width="120" alt="丛林射手 (Keys)">](images/catalog/0000047d.png)<br>Keys | Start opens the archery scene. Score and streak counters render. |
| 象棋新说 | Input response | `0000048a.app` | 12 | 240×320 | 0 | [<img src="images/catalog/0000048a.png" width="120" alt="象棋新说 (Extended)">](images/catalog/0000048a.png)<br>Extended | The board appears and selection moves, but pieces and labels are corrupted. |
| 世纪佳缘 | Input response | `0000048b.app` | 15 | 240×320 | 0 | [<img src="images/catalog/0000048b.png" width="120" alt="世纪佳缘 (Keys)">](images/catalog/0000048b.png)<br>Keys | Home screen opens an account form. Sign-in untested. |
| 花式撞球 | Input response | `000004a2.app` | 12 | 240×320 | 0 | [<img src="images/catalog/000004a2.png" width="120" alt="花式撞球 (Keys)">](images/catalog/000004a2.png)<br>Keys | Menu opens an air-hockey table with paddles and a puck. |
| 跑跑卡丁 | Input response | `000004a3.app` | 18 | 240×320 | 0 | [<img src="images/catalog/000004a3.png" width="120" alt="跑跑卡丁 (Keys)">](images/catalog/000004a3.png)<br>Keys | Title advances to driver selection. Extended shows an upgrade and currency prompt. |
| 对战军棋 | Input response | `000004a9.app` | 11 | 240×320 | 0 | [<img src="images/catalog/000004a9.png" width="120" alt="对战军棋 (Keys)">](images/catalog/000004a9.png)<br>Keys | Title advances to a board of green pieces with damaged labels. |
| 积木拼搭 | Input response | `000004b4.app` | 11 | 320×480 | 0 | [<img src="images/catalog/000004b4.png" width="120" alt="积木拼搭 (Keys)">](images/catalog/000004b4.png)<br>Keys | Start opens the puzzle grid. Some tiles and numbers are corrupted. |
| 手机对讲 | Input response | `000004cd.app` | 39 | 240×320 | 0 | Withheld | Focus moves between prefilled sign-in fields. Screenshot withheld. |
| 火焰纹章 | Input response | `000004da.app` | 14 | 240×320 | 0 | [<img src="images/catalog/000004da.png" width="120" alt="火焰纹章 (Keys)">](images/catalog/000004da.png)<br>Keys | The load screen opens an empty save slot. |
| 仙剑奇侠传 | Input response | `000004dc.app` | 13 | 240×320 | 0 | [<img src="images/catalog/000004dc.png" width="120" alt="仙剑奇侠传 (Keys)">](images/catalog/000004dc.png)<br>Keys | Unpacking reaches 6/6 with broken graphics and stays there through frame 240. |
| 魔塔 | Input response | `000004dd.app` | 18 | 240×320 | 0 | [<img src="images/catalog/000004dd.png" width="120" alt="魔塔 (Keys)">](images/catalog/000004dd.png)<br>Keys | A narrow strip of the tower renders. Most of the frame stays black. |
| 雷电 | Input response | `000004e9.app` | 14 | 240×320 | 0 | [<img src="images/catalog/000004e9.png" width="120" alt="雷电 (Keys)">](images/catalog/000004e9.png)<br>Keys | Menu advances to a text-only introduction, then mission details. |
| 大话西游 | Input response | `000004ea.app` | 14 | 240×320 | 0 | [<img src="images/catalog/000004ea.png" width="120" alt="大话西游 (Keys)">](images/catalog/000004ea.png)<br>Keys | Opening dialogue appears on black. Text overlaps in Extended. |
| 江南洗冤录 | Input response | `000004eb.app` | 12 | 240×320 | 0 | [<img src="images/catalog/000004eb.png" width="120" alt="江南洗冤录 (Extended)">](images/catalog/000004eb.png)<br>Extended | A damaged panel clears. Extended shows dialogue under a black scene. |
| 红警 | Input response | `000004ed.app` | 12 | 240×320 | 0 | [<img src="images/catalog/000004ed.png" width="120" alt="红警 (Keys)">](images/catalog/000004ed.png)<br>Keys | Down selects Options. Extended opens the sound setting. |
| 宠物狗 | Input response | `000004f2.app` | 12 | 240×320 | 0 | [<img src="images/catalog/000004f2.png" width="120" alt="宠物狗 (Keys)">](images/catalog/000004f2.png)<br>Keys | Key prompt advances to instructions for choosing a dog. |
| 消灭星星 | Input response | `00000502.app` | 13 | 240×320 | 0 | [<img src="images/catalog/00000502.png" width="120" alt="消灭星星 (Keys)">](images/catalog/00000502.png)<br>Keys | Pause and tool icons appear after input. The board is almost entirely white. |
| 千炮捕鱼 | Input response | `00000506.app` | 11 | 240×320 | 0 | [<img src="images/catalog/00000506.png" width="120" alt="千炮捕鱼 (Keys)">](images/catalog/00000506.png)<br>Keys | Objective panel advances to a menu. Magenta background and broken sprites persist. |
| 宠物消消看 | Input response | `0000050b.app` | 10 | 240×320 | 0 | [<img src="images/catalog/0000050b.png" width="120" alt="宠物消消看 (Keys)">](images/catalog/0000050b.png)<br>Keys | Pause and item icons appear after input. The playfield is missing. |
| 理财能手 | Input response | `000005f0.app` | 11 | 240×320 | 0 | [<img src="images/catalog/000005f0.png" width="120" alt="理财能手 (Keys)">](images/catalog/000005f0.png)<br>Keys | Expense editor opens with a malformed date. |
| 铁血战将 | Input response | `0000070b.app` | 11 | 240×320 | 0 | [<img src="images/catalog/0000070b.png" width="120" alt="铁血战将 (Soft)">](images/catalog/0000070b.png)<br>Soft | Soft keys advance past sound setup to a firefight and dialogue. |
| 我是特种兵 | Input response | `0000070c.app` | 11 | 240×320 | 0 | [<img src="images/catalog/0000070c.png" width="120" alt="我是特种兵 (Soft)">](images/catalog/0000070c.png)<br>Soft | Sound prompt advances to a street battle and a dialogue box. |
| 潜行狙击 | Input response | `0000070f.app` | 11 | 240×320 | 0 | [<img src="images/catalog/0000070f.png" width="120" alt="潜行狙击 (Soft)">](images/catalog/0000070f.png)<br>Soft | Sound prompt advances to a courtyard scene with characters and dialogue. |
| 韦小宝抢亲斗牛 | Input response | `00000710.app` | 11 | 240×320 | 0 | [<img src="images/catalog/00000710.png" width="120" alt="韦小宝抢亲斗牛 (Soft)">](images/catalog/00000710.png)<br>Soft | Sound prompt advances to a card table with two hands. |
| 新还猪格格 | Input response | `00000712.app` | 10 | 240×320 | 0 | [<img src="images/catalog/00000712.png" width="120" alt="新还猪格格 (Soft)">](images/catalog/00000712.png)<br>Soft | Sound prompt advances to combat with a combo counter and status bars. |
| 盘龙伏魔录 | Input response | `00000713.app` | 10 | 240×320 | 0 | [<img src="images/catalog/00000713.png" width="120" alt="盘龙伏魔录 (Soft)">](images/catalog/00000713.png)<br>Soft | Sound prompt advances to a dark scene with enemies and dialogue. |
| 逆战 | Input response | `00000714.app` | 10 | 240×320 | 0 | [<img src="images/catalog/00000714.png" width="120" alt="逆战 (Soft)">](images/catalog/00000714.png)<br>Soft | Sound prompt advances to an arena with a monster and action buttons. |
| 犀利哥 | Input response | `00000715.app` | 10 | 240×320 | 0 | [<img src="images/catalog/00000715.png" width="120" alt="犀利哥 (Soft)">](images/catalog/00000715.png)<br>Soft | Sound prompt advances to a street scene with a character and text. |
| 傲剑天下 | Input response | `00000716.app` | 10 | 240×320 | 0 | [<img src="images/catalog/00000716.png" width="120" alt="傲剑天下 (Soft)">](images/catalog/00000716.png)<br>Soft | Sound prompt advances to an outdoor dialogue with a large red character. |
| 富二代必须死 | Input response | `00000719.app` | 10 | 240×320 | 0 | [<img src="images/catalog/00000719.png" width="120" alt="富二代必须死 (Soft)">](images/catalog/00000719.png)<br>Soft | Start opens a tutorial dialogue in a room. A pause prompt follows. |
| 地下城极限勇士 | Input response | `0000071a.app` | 10 | 240×320 | 0 | [<img src="images/catalog/0000071a.png" width="120" alt="地下城极限勇士 (Soft)">](images/catalog/0000071a.png)<br>Soft | Sound prompt advances to a dungeon with enemies and a skill bar. |
| 亮剑钓鱼岛 | Input response | `0000071c.app` | 10 | 240×320 | 0 | [<img src="images/catalog/0000071c.png" width="120" alt="亮剑钓鱼岛 (Soft)">](images/catalog/0000071c.png)<br>Soft | Title advances to a mission objective over a battlefield. |
| 血战诸神 | Input response | `0000071d.app` | 10 | 240×320 | 0 | [<img src="images/catalog/0000071d.png" width="120" alt="血战诸神 (Soft)">](images/catalog/0000071d.png)<br>Soft | Title advances to a mountain scene with dialogue. |
| 异世香艳录 | Input response | `0000071f.app` | 10 | 240×320 | 0 | [<img src="images/catalog/0000071f.png" width="120" alt="异世香艳录 (Soft)">](images/catalog/0000071f.png)<br>Soft | Soft keys advance past sound setup to a mode and options menu. |
| 龙珠之进化 | Input response | `00000720.app` | 10 | 240×320 | 0 | [<img src="images/catalog/00000720.png" width="120" alt="龙珠之进化 (Soft)">](images/catalog/00000720.png)<br>Soft | Star field advances to two fighters and an action bar. |
| 计算器 | Input response | `000007ca.app` | 13 | 240×320 | 0 | [<img src="images/catalog/000007ca.png" width="120" alt="计算器 (Keys)">](images/catalog/000007ca.png)<br>Keys | Down selects subtraction on the calculator display. |
| 手机ＱＱ | Input response | `000007cf.app` | 132 | 240×320 | 0 | [<img src="images/catalog/000007cf.png" width="120" alt="手机ＱＱ (Splash)">](images/catalog/000007cf.png)<br>Splash | The MIPS16 applet loads its guest library. Down moves focus from account to password. Login untested. |
| <a name="display-only"></a>AppStoreHD | Display only | `00000005.app` | 15 | 320×320 | 0 | [<img src="images/catalog/00000005.png" width="120" alt="AppStoreHD (Keys)">](images/catalog/00000005.png)<br>Keys | Textured background with a small bar and scattered pixels. No usable store controls visible. |
| Soundboard | Display only | `00000102.app` | 10 | 240×240 | 0 | [<img src="images/catalog/00000102.png" width="120" alt="Soundboard (Keys)">](images/catalog/00000102.png)<br>Keys | A grid of 25 numbered buttons appears. Audio is unavailable. |
| 黄道吉日 | Display only | `000003fa.app` | 27 | 240×320 | 0 | [<img src="images/catalog/000003fa.png" width="120" alt="黄道吉日 (Keys)">](images/catalog/000003fa.png)<br>Keys | Calendar and blank date fields appear. |
| 号码归属 | Display only | `00000405.app` | 75 | 240×320 | 0 | [<img src="images/catalog/00000405.png" width="120" alt="号码归属 (Keys)">](images/catalog/00000405.png)<br>Keys | Lookup form and numeric field render. No lookup result verified. |
| 网络时钟 | Display only | `00000436.app` | 26 | 240×320 | 0 | [<img src="images/catalog/00000436.png" width="120" alt="网络时钟 (Keys)">](images/catalog/00000436.png)<br>Keys | Clock renders with an invalid date and damaged digits. |
| 整蛊专家 | Display only | `0000045d.app` | 14 | 240×320 | 0 | [<img src="images/catalog/0000045d.png" width="120" alt="整蛊专家 (Keys)">](images/catalog/0000045d.png)<br>Keys | A grid of prank options appears. |
| 水果忍者 | Display only | `0000046e.app` | 18 | 240×400 | 0 | [<img src="images/catalog/0000046e.png" width="120" alt="水果忍者 (Keys)">](images/catalog/0000046e.png)<br>Keys | Only two small icons render on an otherwise white screen. |
| 十二生肖 | Display only | `00000472.app` | 19 | 240×320 | 0 | [<img src="images/catalog/00000472.png" width="120" alt="十二生肖 (Extended)">](images/catalog/00000472.png)<br>Extended | Zodiac menu and date fields appear in Extended. |
| 吞食宇宙 | Display only | `000004a0.app` | 10 | 240×320 | 0 | [<img src="images/catalog/000004a0.png" width="120" alt="吞食宇宙 (Keys)">](images/catalog/000004a0.png)<br>Keys | Score digits and streaked graphics on white. No clear game scene. |
| 毛球弹射 | Display only | `000004d0.app` | 10 | 320×480 | 0 | [<img src="images/catalog/000004d0.png" width="120" alt="毛球弹射 (Keys)">](images/catalog/000004d0.png)<br>Keys | Two clipped, rotated buttons appear on a magenta background. |
| 军魂 | Display only | `000004ef.app` | 12 | 240×320 | 0 | [<img src="images/catalog/000004ef.png" width="120" alt="军魂 (Extended)">](images/catalog/000004ef.png)<br>Extended | A key prompt gives way to a resource loading message. |
| 奇缘幻境Ⅲ | Display only | `000004fe.app` | 1000 | 240×320 | 0 | [<img src="images/catalog/000004fe.png" width="120" alt="奇缘幻境Ⅲ (Keys)">](images/catalog/000004fe.png)<br>Keys | Version check and progress bar remain on screen. |
| 樱花飞舞 | Display only | `theme/00000bbb/00000bbb.app` | 16 | 240×400 | 0 | [<img src="images/catalog/00000bbb.png" width="120" alt="樱花飞舞 (Keys)">](images/catalog/00000bbb.png)<br>Keys | Pink particle trails render over white. |
| 海底世界 | Display only | `theme/00000bd6/00000bd6.app` | 16 | 240×400 | 0 | [<img src="images/catalog/00000bd6.png" width="120" alt="海底世界 (Keys)">](images/catalog/00000bd6.png)<br>Keys | Horizontal bands and a corner icon render. The underwater scene is missing. |
| 记忆卡片 | Display only | `theme/00000c0d/00000c0d.app` | 16 | 240×400 | 0 | [<img src="images/catalog/00000c0d.png" width="120" alt="记忆卡片 (Keys)">](images/catalog/00000c0d.png)<br>Keys | A strip of photos appears at the bottom of an otherwise white frame. |
| <a name="single-colour"></a>一点阅读 | Single colour | `00000424.app` | 11 | 240×320 | 0 | — | White at all four checkpoints. |
| 品阅书城 | Single colour | `00000425.app` | 10 | 240×320 | 0 | — | White at all four checkpoints. |
| 移动飞信 | Single colour | `00000430.app` | 67 | 240×320 | 0 | — | White at all four checkpoints. |
| 手机MSN | Single colour | `00000437.app` | 62 | 240×320 | 0 | — | White at all four checkpoints. |
| 植物VS僵尸 | Single colour | `00000440.app` | 30 | 240×320 | 0 | — | White at all four checkpoints. |
| MSN | Single colour | `00000451.app` | 15 | 240×320 | 0 | — | White at all four checkpoints. |
| 课程表 | Single colour | `0000046d.app` | 20 | 240×320 | 0 | — | White at all four checkpoints. |
| 会说话的猫 | Single colour | `0000046f.app` | 29 | 240×320 | 0 | — | Black at all four checkpoints. |
| 企鹅吃鱼 | Single colour | `000004c8.app` | 12 | 320×480 | 0 | — | White at all four checkpoints. |
| 赏裙悦目 | Single colour | `000004ca.app` | 10 | 240×320 | 0 | — | White at all four checkpoints. |
| 掘金勇士 | Single colour | `000004cb.app` | 11 | 240×400 | 0 | — | White at all four checkpoints. |
| 糖果忍猫 | Single colour | `000004cc.app` | 13 | 240×320 | 0 | — | Black at all four checkpoints. |
| 手机浏览器 | Single colour | `000004d1.app` | 120 | 240×320 | 0 | — | White at all four checkpoints. |
| 时空碎片 | Single colour | `000004d4.app` | 11 | 320×480 | 0 | — | White at all four checkpoints. |
| 豌豆大战僵尸 | Single colour | `000004e1.app` | 12 | 240×320 | 0 | — | White at all four checkpoints. |
| 微信 | Single colour | `000004ff.app` | 91 | 240×320 | 0 | — | White at all four checkpoints. |
| 书客阅读 | Single colour | `0000050c.app` | 33 | 240×320 | 0 | — | White at all four checkpoints. |
| 掌盟下载器 | Single colour | `00001388.app` | 63 | 240×320 | 0 | — | White at all four checkpoints. |
| 账户中心 | Single colour | `00001389.app` | 28 | 240×320 | 0 | — | White at all four checkpoints. |
| 评论中心 | Single colour | `0000138a.app` | 21 | 240×320 | 0 | — | The MIPS16 standalone event handler returns immediately. All four frames are white. The host-provided interface is unavailable. |
| 锁屏大厅 | Single colour | `theme/00000002/00000002.app` | 28 | 240×320 | 0 | — | White at all four checkpoints. |
| 壁纸大厅 | Single colour | `theme/00000003/00000003.app` | 30 | 240×320 | 0 | — | White at all four checkpoints. |
| 妄撮美女 | Single colour | `theme/00000bb9/00000bb9.app` | 19 | 240×400 | 0 | — | White at all four checkpoints. |
| 乱花丛蝶 | Single colour | `theme/00000bf7/00000bf7.app` | 21 | 240×400 | 0 | — | White at all four checkpoints. |
| <a name="call-failures"></a>掌盟互娱 | Call failures | `00000001.app` | 101 | 240×320 | 1 / 1 / 7 / 17 | — | White at all four checkpoints. |
| 炫彩图铃 | Call failures | `000003e8.app` | 38 | 240×320 | 0 / 0 / 2 / 2 | [<img src="images/catalog/000003e8.png" width="120" alt="炫彩图铃 (Keys)">](images/catalog/000003e8.png)<br>Keys | Down highlights popular downloads. Extended reaches a wait prompt. |
| 街头霸王 | Call failures | `00000432.app` | 20 | 240×320 | 0 / 0 / 0 / 1 | [<img src="images/catalog/00000432.png" width="120" alt="街头霸王 (Keys)">](images/catalog/00000432.png)<br>Keys | Character selection renders. Extended reports a failure at the loading screen. |
| 个人评测 | Call failures | `00000458.app` | 16 | 240×320 | 0 / 0 / 0 / 5 | [<img src="images/catalog/00000458.png" width="120" alt="个人评测 (Keys)">](images/catalog/00000458.png)<br>Keys | IQ tab renders. Extended records five failed calls. |
| Hello World | Call failures | `00000459.app` | 10 | 240×240 | 1 / 1 / 1 / 1 | — | White at all four checkpoints. Header ID `00000104` differs from the filename. |
| 手机卫士 | Call failures | `00000470.app` | 23 | 320×480 | 1 / 1 / 1 / 1 | — | White at all four checkpoints. |
| 摩托赛车 | Call failures | `0000048d.app` | 15 | 240×320 | 0 / 0 / 1 / 3 | — | Black frame. Failures start in the key runs. |
| 拇指天气 | Call failures | `00000493.app` | 13 | 240×400 | 1 / 1 / 1 / 1 | — | White at all four checkpoints. |
| 吹裙飘飘 | Call failures | `00000494.app` | 21 | 240×320 | 15 / 37 / 37 / 120 | Withheld | Only part of the scene renders. Failures recur even when idle. |
| 魔法书院 | Call failures | `00000501.app` | 991 | 240×320 | 0 / 0 / 2 / 2 | [<img src="images/catalog/00000501.png" width="120" alt="魔法书院 (Keys)">](images/catalog/00000501.png)<br>Keys | Bookshelf categories render. Extended reaches a wait prompt. |
| 绿色布丁 | Call failures | `00000504.app` | 11 | 176×220 | 2 / 2 / 2 / 2 | — | White at all four checkpoints. |
| 手机定位 | Call failures | `00000508.app` | 40 | 240×320 | 1 / 1 / 1 / 1 | — | White at all four checkpoints. |
| 开心消消消 | Call failures | `0000050d.app` | 12 | 240×320 | 1 / 1 / 1 / 1 | — | Black at all four checkpoints. |
| 炫彩图铃 | Call failures | `00000516.app` | 102 | 240×320 | 0 / 0 / 2 / 2 | [<img src="images/catalog/00000516.png" width="120" alt="炫彩图铃 (Keys)">](images/catalog/00000516.png)<br>Keys | Download selection changes. Extended reaches a wait prompt. |
| 掌盟书院 | Call failures | `000005ec.app` | 11 | 240×320 | 0 / 0 / 2 / 2 | [<img src="images/catalog/000005ec.png" width="120" alt="掌盟书院 (Keys)">](images/catalog/000005ec.png)<br>Keys | Book categories and a highlight render. Calls fail with input. |
| 掌上书院 | Call failures | `000005ed.app` | 11 | 240×320 | 0 / 0 / 2 / 2 | [<img src="images/catalog/000005ed.png" width="120" alt="掌上书院 (Keys)">](images/catalog/000005ed.png)<br>Keys | Library categories and a highlight render. Calls fail with input. |
| 安全卫士 | Call failures | `000005ee.app` | 11 | 240×320 | 1 / 1 / 1 / 1 | — | White at all four checkpoints. |
| 每日一图 | Call failures | `000005ef.app` | 11 | 240×320 | 0 / 0 / 2 / 2 | [<img src="images/catalog/000005ef.png" width="120" alt="每日一图 (Keys)">](images/catalog/000005ef.png)<br>Keys | Download selection changes. Extended reaches a wait prompt. |
| 宝贝听书 | Call failures | `000005f9.app` | 18 | 272×480 | 1 / 1 / 1 / 1 | — | White at all four checkpoints. |
| 孙尚香 | Call failures | `0000072b.app` | 11 | 240×320 | 1 / 1 / 1 / 1 | — | Black at all four checkpoints. |
| 斗地主 | Call failures | `00000731.app` | 10 | 240×320 | 16 / 38 / 40 / 123 | — | Black at all four checkpoints. |
| 丛林之狐 | Call failures | `00000733.app` | 10 | 240×320 | 16 / 38 / 39 / 122 | — | Black at all four checkpoints. |
| 泡泡猎人 | Call failures | `00000734.app` | 10 | 240×320 | 16 / 38 / 38 / 121 | — | Black at all four checkpoints. |
| 有声小说 | Call failures | `00001b62.app` | 12 | 240×320 | 1 / 1 / 1 / 1 | — | White at all four checkpoints. |
| 曲苑汇听 | Call failures | `00001b63.app` | 11 | 240×320 | 1 / 1 / 1 / 1 | — | White at all four checkpoints. |

## Baseline runs

All four profiles booted 164 packages. Each run starts with a fresh save
directory and the default screen selection. Companion files and shared data
remain available for reads. **Clean** means every guest call returned within
its budget. **Varied** means the final frame contains multiple colours,
including any rendering artifacts.

- **Idle** (30 frames, no input) — 148 clean, 121 varied, 120 both.
- **Control** (75 frames, no input) — 148 clean, 122 varied, 121 both.
- **Keys** (75 frames, OK twice then Down) — 141 clean, 124 varied, 117 both.
- **Extended** (240 frames, Keys then five more OK presses) — 139 clean, 124 varied, 115 both.

The Control and Keys frames differed for 100 packages. The ratings use
visual comparisons of the screens and targeted replays. Animation or a
different pixel count alone does not establish interaction.

## Reproducing the batch runs

Use an unpacked platform root containing the application directories,
`data/`, `lib/` and, when available, `theme/`. Keep each package with its
[companion files](Game-File-Formats.md#companion-resources). Only run trusted
packages. No game files are distributed here.

From the repository root in PowerShell 7.2 or later, run the
[batch script](../scripts/batch-screenshots.ps1). With no `-Binary` it builds
the release version of `zmaee_regress`. The default Gallery profile writes
the selected captures to `docs/images/catalog/`. Use an empty
`-OutputDirectory` for a different collection and review captures before
publishing them.

```powershell
$root = 'path/to/zmaee'
./scripts/batch-screenshots.ps1 -GameDirectory $root
```

The script finds packages recursively, runs each in a separate process and
discards its temporary save overlay. Run trees with duplicate package
filenames separately. For the four full comparisons, choose a fresh output
directory for each profile. These runs also save solid frames and can
contain account details. Keep them private.

```powershell
foreach ($profile in 'Idle', 'Control', 'Keys', 'Extended') {
    $rows = ./scripts/batch-screenshots.ps1 -GameDirectory $root -Profile $profile -OutputDirectory "tmp/work/compatibility/$profile"
    $rows | Group-Object Booted, Varied | Select-Object Name, Count
    ($rows | Where-Object { $_.Booted -and $_.Failures -eq 0 } | Measure-Object).Count
}
```

Frame numbers start at 1. The Keys profile presses OK (25) on frames 20 and
40 and Down (14) on frame 55. Extended adds OK on frames 90, 120, 150, 180 and
210. Soft runs for 240 frames with left soft (10) on frames 20, 60 and
140 and OK on frames 100, 180 and 210. Each press lasts two frames
except Down, which lasts three.

For a single package, `zmaee_regress` accepts `--strict-calls` to return a
failure on a boot or call error, `--slots` for service counts and
`--screen WxH` to override the display. The following targeted checks
use `zmaee_headless` from `cargo build --release -p zmaeeemu-tools`.

## Directional checks

Run the same package three times to frame 95 with fresh save directories.
The runs share the Keys sequence through frame 58. The first two differ
only in direction. The third adds OK to the Right run.

```powershell
$app = Join-Path $root '000004a6/000004a6.app'
$keys = '20:down:25;22:up:25;40:down:25;42:up:25;55:down:14;58:up:14'
$checks = @{
    left  = '61:down:15;64:up:15'
    right = '61:down:16;64:up:16'
    press = '61:down:16;64:up:16;80:down:25;82:up:25'
}
foreach ($name in $checks.Keys) {
    $dir = "tmp/work/controls/$([guid]::NewGuid())"
    ./target/release/zmaee_headless $app --frames 95 --keys "$keys;$($checks[$name])" --save-dir "$dir/save" --screenshot "$dir/$name.png"
}
```

Compare Left with Right for 落井下石, 贪吃蛇 and 炸弹小子. Compare Right with
Right plus OK for 翻图识记, 一笔翻块 and 经典扫雷. All six packages completed
these checks with zero failed calls.

## Touch and drag verification

In 雷霆战机 two OK presses start the flight. At frame 125 the red plane
is near the bottom centre in the control and farther up and right after
the drag. Both runs completed with zero failed calls. For the control,
omit `--touch` and its argument and use separate save and output paths.

```sh
target/release/zmaee_headless path/to/00000409.app --save-dir drag-save --frames 125 --keys "20:down:25;22:up:25;40:down:25;42:up:25" --touch "95:120,287;100:140,267;105:160,247;110:180,227;115:200,207;116:up" --screenshot drag.png
```

Left shows OK presses only. Right shows the same presses followed by a drag.

![Player plane at lower centre](images/00000409-still.png)
![Player plane moved up and right](images/00000409-drag.png)

## Known limitations

- Audio output and save states are unavailable. A sound prompt tests UI navigation only.
- Overlapping text, missing tiles, incorrect orientation and incomplete loading screens remain visible in the captures.
- Unsupported service slots can return diagnostic objects or neutral values.
  The emulator does not load guest extensions as host code, make purchases or access online services.
- These checks exercise the headless core. See [Standalone Emulator](Standalone-Emulator.md)
  and [RetroArch Core](RetroArch-Core.md) for keyboard, virtual keypad, RetroPad and pointer controls.
