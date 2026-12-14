# zrop

macOS 菜单栏截屏工具。A menu bar screenshot tool for macOS.

[中文](#中文) · [English](#english)

## 中文

### 功能

- 点菜单栏图标里的「截屏」，或在任何地方按 **⌘1**（可在首选项里修改）。所有屏幕会先定格，然后：
  - 单击某块屏幕的菜单栏，截取整块屏幕；
  - 单击某个窗口，截取这个窗口，即使它被其他窗口挡住一部分；
  - 拖动鼠标，截取一块区域，选好后拖动边线还可以调整范围。
- 截取前可以加标注：线条、箭头、矩形框、椭圆圈、文字、随笔和模糊，支持撤销和重做。
- 最后选「保存」（⌘S）或「复制」（⌘C 或回车），按 Esc 取消。
- 界面语言：简体中文、繁體中文、English、Suomi、Español。

### 系统要求

macOS 12.3 或更高版本，Apple 芯片。目前只提供 macOS 版本。

第一次截屏时，macOS 会请求「屏幕录制」权限，需要在「系统设置 › 隐私与安全性」里允许 zrop。

### 隐私

zrop 不联网，不会向外发送任何信息：

- 截图只保存在你选择的位置，或者只放进剪贴板。
- 没有统计、遥测、崩溃上报，也没有自动更新。
- 只在本机保存少量设置，不含任何截图内容：
  - 快捷键、语言和保存位置，存在 `~/Library/Application Support/com.koticatlab.zrop/` 的设置文件里；
  - 标注上次用的颜色和粗细，存在界面所用的系统网页组件（WebKit）的本地存储里，位于 `~/Library/WebKit/com.koticatlab.zrop/`，WebKit 自己的少量内部数据也在这里；
  - 在首选项里打开「登录时打开」后，zrop 会登记为系统的登录项（「系统设置 › 通用 › 登录项」里可见），关掉时取消；在 macOS 12 上则是一个启动项文件 `~/Library/LaunchAgents/com.koticatlab.zrop.plist`，关掉时删除。
- 截屏时定格的画面只在内存里，不会写入硬盘缓存。

## English

### Features

- Choose **Take Screenshot** from the menu bar icon, or press **⌘1** anywhere (you can change it in Preferences). Every screen freezes, then:
  - click a screen's menu bar to capture that whole screen;
  - click a window to capture that window, even when other windows partly cover it;
  - drag to capture an area, then drag its edges to adjust it.
- Before capturing you can annotate: line, arrow, rectangle, ellipse, text, pen and blur, with undo and redo.
- Finish with **Save** (⌘S) or **Copy** (⌘C or Enter). Press Esc to cancel.
- Interface languages: Simplified Chinese, Traditional Chinese, English, Finnish and Spanish.

### Requirements

macOS 12.3 or later, on Apple silicon. Only macOS is available for now.

The first capture asks for the Screen Recording permission; allow zrop in System Settings › Privacy & Security.

### Privacy

zrop never goes online and sends nothing anywhere:

- Screenshots go only to the place you choose, or only to the clipboard.
- There are no analytics, telemetry, crash reports or automatic updates.
- It keeps a few settings on this Mac only, never any screenshot content:
  - the shortcut, language and save location, in a settings file in `~/Library/Application Support/com.koticatlab.zrop/`;
  - the annotation color and width used last, in the local storage of the system web view (WebKit) that draws the interface, in `~/Library/WebKit/com.koticatlab.zrop/`, where WebKit also keeps a little data of its own;
  - with Open at login turned on in Preferences, zrop is registered as a login item (shown in System Settings › General › Login Items) until it is turned off; on macOS 12 it is a launch agent file instead, `~/Library/LaunchAgents/com.koticatlab.zrop.plist`, removed when it is turned off.
- The frozen screen shown while capturing stays in memory and is never written to a disk cache.

## Development

Requires Rust (stable), Node.js 20+ and the [Tauri prerequisites](https://tauri.app/start/prerequisites/) for macOS.

```sh
npm install
npm run tauri dev      # run the app with hot reload
```

To build a signed and notarized `.dmg`:

```sh
scripts/release-macos.sh
```

The script uses the Developer ID Application certificate in the keychain and notarization credentials saved once in the keychain (see the top of the script). Nothing secret is stored in the repository.

```
src/          front end (Vite + TypeScript): selection overlay, annotations, Preferences
src-tauri/    Rust app (Tauri 2): capture, shortcut, menu bar, clipboard, saving
```

## License

Copyright © 2026 Zhou Yang. Released under the [MIT License](LICENSE).
