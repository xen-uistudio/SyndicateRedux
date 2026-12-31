<!--
SPDX-FileCopyrightText: 2026 Patrick Pohl
SPDX-License-Identifier: GPL-3.0-only
-->
# How to play Syndicate Redux

**English** · [Deutsch](HOWTO.de.md) · [Back to the README](../README.md)

From the start to your first mission, and what is new compared with the original. You need the
[GOG version of Syndicate Wars](https://www.gog.com/en/game/syndicate_wars); we have not tested any other. Syndicate Redux contains no
game files.

1. [Start the launcher](#1-start-the-launcher)
2. [Prepare your agents](#2-prepare-your-agents)
3. [In the mission](#3-in-the-mission)
4. [Persuaded people](#4-persuaded-people)
5. [Pause, settings and cheats](#5-pause-settings-and-cheats)
6. [If something does not work](#6-if-something-does-not-work)

## 1. Start the launcher

![The launcher](images/en/launcher.jpg)

The launcher looks for the GOG version in the usual places. If it says "Ready to deploy", click **Play**; otherwise pick the game folder
with **Choose folder**. You switch between English and German at the top right. Music comes from the CD image `game.gog`. Every
key used in missions can be changed under "Controls".

## 2. Prepare your agents

Outside missions the launcher has its own menus. The overview leads into the mission in three steps: read your orders, prepare
your agents, set off. The next one is lit.

![Equipment](images/en/equipment.jpg)

- **Choose:** in the cryo chamber and in equipment all agents stand in one list on the left. Tick one to four of them, whoever you
  like: they move to the top and go on the mission. The others can be equipped and modified as well.
- **Hand over weapons:** drag a weapon onto an agent, or use "Hand over" and click the agent.
- **Modify:** the cryo chamber shows which level is fitted, available, not researched yet, or missing a requirement.

![Cryo chamber](images/en/cryo.jpg)

Weapons and body parts are shown with the films and sounds of the original, read from your copy of the game. A click repeats them.
The original still does the calculating, so prices, rules and saved games stay the same. On the world map you then pick the city and
click **Start mission**:

![World map](images/en/map.jpg)

## 3. In the mission

![In the mission](images/en/mission.jpg)

- **Top:** your agents with heart monitor, health, energy, weapon and mood. The buttons switch group, energy shield and medikit.
- **Bottom left:** the scanner with buildings, people, vehicles and targets, and the next objective below it.
  The button above it is the thermal view.

| Input | Action |
|---|---|
| Left click on the ground | go there |
| Right click on an enemy | attack |
| Right click on a weapon in the HUD | the whole group draws it, or the next best one; again puts all weapons away |
| Mouse wheel | zoom, twice as far out as in the original |
| Page Up / Page Down | rotate the view |
| E | persuaded people |
| F5 / F9 | quick save / quick load |
| Esc | pause |
| F11 | full screen |

Point at a weapon or briefcase on the ground to see its name and picture. **Armed explosives flash red and blue**, faster just
before they go off; a mine that merely lies on the ground stays dark. Until you first zoom yourself, the view follows the weapon as in the
original. Clicks hit the ground exactly where the pointer is; the original ignored its own perspective.

![A see-through building](images/en/see-through.jpg)

If a building hides one of your agents, it turns see-through and only its edges remain.

## 4. Persuaded people

You can control persuaded people, which the original cannot do. Below the agents you see how many follow you. Key **E** or a click
there opens their menu and selects them all; E again or selecting an agent closes it. They can only be clicked in the scene while the
menu is open.

- A click on a kind or a person selects just those, Ctrl adds more. Selected people stand in a circle.
- Click the ground to send them there, right-click an enemy to attack, click a weapon on the ground to have it fetched.
- "Hold" makes them stay, "Follow" or a click on an agent in the scene calls them back.
- A click on one of their weapons draws it or puts it away, the arrow next to it drops it.
- "Release" lets them go. Enemies are enemies again at once, so better take their weapons first.

Anyone without an order behaves as in the original. The taser is not offered because it frees persuaded people nearby.

## 5. Pause, settings and cheats

![Pause menu](images/en/pause.jpg)

**Esc** opens the pause menu with volume, quick save, "Restart mission", graphics and cheats. Outside missions Esc opens graphics and
cheats, too. Videos are skipped with Esc.

**Quick saving** keeps a running mission exactly as it is: **F5** saves, **F9** loads. The original only saves between missions; its
saved games are not touched.

- There is one quick save; the next one replaces it. It also holds your money, agents and research at that moment.
- F9 works at any time, even from the intro or the menus. There it is also in the list of saved games.
- What you have achieved since the quick save is gone after loading, unless you saved it the normal way.
- There is no quick saving in a one-life game.

| Setting | Effect |
|---|---|
| Frame rate in missions | original, 30, 60 or 120; the game speed does not change |
| Graphics quality | anti-aliasing, resolution and detail of shadows and reflections; choose a lower one if the game runs slowly |
| New graphics engine | draws missions on the graphics card; off: the routines of the original |
| Shadows and lighting | shadows of the city and vehicles, light from lamps, shots and explosions |
| Fog and wet streets | haze, halos around lamps, reflections on level ground |
| See-through buildings | a building that hides an agent or a followed vehicle turns see-through as a whole, only its edges remain |
| Widescreen | fills the width of the window up to 2.4:1; pause menu and videos stay 4:3 |
| Graphics card | on Windows computers with two of them, in the launcher; applies after a restart |

The cheats add money and scientists, let research days pass, and switch on unlimited health, energy, stamina and ammo or a
Persuadertron that works on everyone; these switches last until the game ends. In a mission they can also revive dead agents or win at
once; the game then goes on with Enter.

## 6. If something does not work

- **The launcher does not find the game:** choose the folder of the GOG version, or its subfolder `SWARS`.
- **No music:** the CD image `game.gog` must be in the game folder.
- **The game runs slowly:** lower the graphics quality or switch off widescreen or fog.
- **Something else:** open an [issue](../../../issues) and attach `syndicateredux.log` from
  `%LOCALAPPDATA%\syndicateredux.launcher`. Please never attach game files, nor `schnellspielstand.bin`: it holds the memory of the
  running game.

---

*Syndicate Wars*, including its name, trademarks and the graphics visible in these pictures, belongs to Electronic Arts Inc. or the
respective owners. The pictures only show how to use Syndicate Redux and are not covered by its licence. This is an unofficial fan
project, see the [disclaimer](../README.md#disclaimer-and-rights-to-the-original-game).
