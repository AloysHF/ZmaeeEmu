/*
 * ZmaeeEmu project site behaviour: zh/en labels, application gallery,
 * lightbox preview, animated counters, reveal-on-scroll and mobile nav.
 */
(function () {
  'use strict';

  document.documentElement.classList.add('js');

  /* ------------------------------------------------------------- i18n */

  var translations = {
    zh: {
      'meta.title': 'ZmaeeEmu — 让掌盟互娱应用在桌面与浏览器重生',
      'meta.desc': 'ZmaeeEmu 用纯 Rust 运行掌盟互娱（ZMAEE）功能机 .app 应用：ARM/Thumb + MIPS16 解释内核、平台服务桥、RGB565 显示与文字、图像解码、存档覆盖层，以及桌面、RetroArch 与浏览器前端。',
      'brand.tag': '掌盟互娱模拟器',
      'nav.features': '核心特性',
      'nav.gallery': '应用画廊',
      'nav.architecture': '技术架构',
      'nav.quickstart': '快速开始',
      'nav.play': '在线试玩',
      'hero.bannerAlt': 'ZmaeeEmu 标志横幅',
      'hero.title': '让掌盟互娱应用<br>在<span class="neon">桌面与浏览器</span>重生',
      'hero.lead': 'ZmaeeEmu 直接加载 <strong>.app</strong> 可执行容器，在纯 Rust 的 ARM/Thumb + MIPS16 内核中运行功能机的掌盟互娱（ZMAEE）应用，并补齐它们调用的平台服务：内存与字符串、定时器、图层显示、图像解码和文件系统。',
      'hero.play': '▶ 在线试玩',
      'hero.download': '下载最新版本',
      'hero.source': '查看源码 ↗',
      'hero.tag1': '纯 Rust 内核',
      'hero.tag2': 'ARM/Thumb + MIPS16 解释执行',
      'hero.tag3': '240×320 · RGB565 · 20 fps',
      'hero.shotAlt': '三国情仇在 ZmaeeEmu 中运行的截图',
      'hero.note': '实际捕获画面 · 75 帧脚本运行 · 0 失败调用',
      'about.title': '什么是掌盟互娱 / ZMAEE 应用？',
      'about.p1': '掌盟互娱（ZMAEE）应用把原生 <strong>ARM/Thumb + MIPS16</strong> 机器码封装在 <code>.app</code> 容器中：392 字节（<code>0x188</code>）标准头部之后是程序代码，随应用一起分发的还有 <code>res/</code>、<code>data/</code>、资源包和位图/图标等伴随资源。',
      'about.p2': 'ZmaeeEmu 将应用映射到来宾内存，从入口 <code>0x188</code> 执行代码，并通过根 API 表与 Shell、文件、显示、图像等服务的 vtable 逐槽位桥接平台行为；同一套核心驱动桌面窗口、RetroArch 核心与浏览器构建。',
      'flow.1title': 'ZMAEE 平台',
      'flow.1sub': '掌盟互娱功能机应用环境',
      'flow.2title': '.app 应用',
      'flow.2sub': '392 字节头 · ARM/Thumb + MIPS16 代码 · 伴随资源',
      'flow.3sub': '桌面窗口 · RetroArch 核心 · 浏览器 WebAssembly',
      'stats.1label': '已测试应用包',
      'stats.1sub': '164 个启动 · 139 个四轮均无调用失败',
      'stats.2label': '默认屏幕',
      'stats.2sub': 'RGB565 输出 · 20 fps',
      'stats.3label': '运行前端',
      'stats.3sub': 'Standalone · RetroArch · EmulatorJS',
      'stats.4label': '发布包',
      'stats.4sub': '桌面、libretro 与浏览器产物',
      'features.title': '核心特性',
      'features.sub': '从容器解析到显示与存档，每一层都按平台实际行为实现。',
      'f1.title': '.app 容器解析',
      'f1.desc': '校验 392 字节头、读取 applet 元数据与声明屏幕范围；负载映射后来宾地址等于文件偏移，原始头部保留在来宾内存中。',
      'f2.title': 'ARM/Thumb + MIPS16 执行内核',
      'f2.desc': '支持 ARMv4T、部分 ARMv5TE 扩展和部分小端 MIPS16 指令。内核可以重定位 MIPS16 应用和配套动态库，并限制每次回调执行的指令数。',
      'f3.title': '平台服务桥',
      'f3.desc': '根 API 表与 Shell、FileManager、Display、IImage、Surface、CBK 的 vtable：来宾堆、UTF-8/UCS-2 转换、字符串与数学、随机数、定时器、回调记录；未知槽位会被记录计数，不加载宿主 DLL。',
      'f4.title': '图层与中文文字',
      'f4.desc': '16 个图层槽，<code>Update</code> / <code>UpdateEx</code> 区域合成，填充、线段与裁剪，内嵌 16px Unicode 字形渲染 UCS-2 文本，以及带缩放、源裁剪、镜像/旋转与透明色的位块传输。',
      'f5.title': '图像解码与位图池',
      'f5.desc': '从伴随资源或内联字节解码 PNG、JPEG、GIF、BMP 与 <code>ZMBM</code>，填充 64 对来宾可见的 <code>IImage</code> / <code>IBitmap</code> 对象与独立像素缓冲区。',
      'f6.title': '文件系统与多端前端',
      'f6.desc': '只读资源目录叠加可写存档层，句柄独立游标并在退出或重置时落盘；桌面窗口、libretro 核心与 EmulatorJS wasm 包共用同一核心，另有四个诊断与回归工具。',
      'gallery.title': '应用画廊',
      'gallery.sub': '精选实测截图，点击可放大查看。完整逐项观察与复现脚本见兼容性文档。',
      'gallery.trackAria': '应用截图',
      'gallery.note': '截图只证明对应帧被正常渲染；逐款状态、视觉缺陷与脚本见',
      'gallery.link': 'Game-Compatibility 文档',
      'gallery.badge': '75 帧 · 0 失败调用',
      'gallery.prev': '上一屏',
      'gallery.next': '下一屏',
      'arch.title': '技术架构',
      'arch.sub': '核心保持平台无关，前端各自负责窗口、输入与呈现。',
      'arch.f1': '桌面窗口前端 · minifb / 鼠标触摸',
      'arch.f2': 'libretro 核心 · RGB565 / RetroPad / 指针',
      'arch.f3': 'EmulatorJS WebAssembly 核心',
      'arch.f4': '诊断与回归工具',
      'arch.coreSub': '平台无关的模拟器核心',
      'chip.format': '.app 容器',
      'chip.machine': '服务分发',
      'chip.gfx': '图层与文字',
      'chip.image': '解码',
      'chip.fs': '存档覆盖',
      'chip.cbk': '资源包',
      'qs.title': '快速开始',
      'qs.sub': '三条路径把 .app 应用跑起来：浏览器、桌面或 RetroArch。',
      'qs1.title': '在线试玩',
      'qs1.s1': '打开试玩页，选择本机上的自包含 ZIP 包（.app 主程序与伴随资源保持原目录结构），或直接拖入页面。',
      'qs1.s2': 'EmulatorJS 加载 ZmaeeEmu WebAssembly 核心；文件只在浏览器本地处理，不会上传。',
      'qs1.code': 'play.html  ←  自包含 ZIP 包',
      'qs2.title': '桌面运行',
      'qs2.s1': '从 Releases 下载独立程序，或从源码构建并运行：',
      'qs2.s2': '保持 .app 与伴随资源的原始目录结构；可用鼠标左键模拟触摸与拖动。',
      'qs3.title': 'RetroArch 核心',
      'qs3.s1': '构建核心，并把 zmaeeemu_libretro.info 放入 RetroArch 的 info/ 目录：',
      'qs3.s2': '将产物重命名为 zmaeeemu_libretro.dll（Linux 为 .so，macOS 为 .dylib）放入 cores/，再把未打包的 .app 作为内容加载。',
      'play.badge': '无需安装 · 浏览器直接运行',
      'play.title': '在浏览器里试玩掌盟互娱应用',
      'play.desc': '选择本机的自包含 ZIP 包，EmulatorJS 会加载 ZmaeeEmu WebAssembly 核心在浏览器中运行：240×320 RGB565 画面、RetroPad 与键盘映射、鼠标/触屏指针。文件不会被上传。',
      'play.button': '▶ 进入试玩页',
      'play.alt': '反恐风暴运行截图',
      'footer.blurb': '纯 Rust 的掌盟互娱（ZMAEE）功能机应用模拟器。本站不分发任何游戏数据，请使用自己合法持有的 .app 与伴随资源文件。',
      'footer.project': '项目',
      'footer.releases': 'Releases 下载',
      'footer.compat': '应用兼容性',
      'footer.formats': '.app 文件格式',
      'footer.docs': '文档',
      'footer.standalone': '独立模拟器',
      'footer.retro': 'RetroArch 核心',
      'footer.wasm': 'EmulatorJS 核心',
      'footer.arch': '架构说明',
      'footer.community': '社区',
      'footer.qq': 'QQ 群',
      'footer.license': 'BSD 3-Clause License © 2026 Aloys. Built with 🦀 Rust.',
      'footer.era': '向功能机小游戏时代致敬',
      'lightbox.aria': '截图预览',
      'lightbox.close': '关闭预览'
    },
    en: {
      'meta.title': 'ZmaeeEmu — Bring ZMAEE apps back on desktop & browser',
      'meta.desc': 'ZmaeeEmu runs ZMAEE feature-phone .app applications in pure Rust: an ARM/Thumb + MIPS16 interpreter, platform service bridge, RGB565 display and text, image decoding, save overlay, and desktop, RetroArch and browser frontends.',
      'brand.tag': 'ZMAEE Emulator',
      'nav.features': 'Features',
      'nav.gallery': 'Gallery',
      'nav.architecture': 'Architecture',
      'nav.quickstart': 'Quick Start',
      'nav.play': 'Play Online',
      'hero.bannerAlt': 'ZmaeeEmu logo banner',
      'hero.title': 'Bring ZMAEE apps back<br>on <span class="neon">desktop &amp; browser</span>',
      'hero.lead': 'ZmaeeEmu loads <strong>.app</strong> executable containers directly and runs feature-phone ZMAEE applications on a pure-Rust ARM/Thumb + MIPS16 core, bridging the platform services they call: memory and strings, timers, layered display, image decoding and the file system.',
      'hero.play': '▶ Play Online',
      'hero.download': 'Download Latest',
      'hero.source': 'View Source ↗',
      'hero.tag1': 'Pure Rust core',
      'hero.tag2': 'ARM/Thumb + MIPS16 interpreter',
      'hero.tag3': '240×320 · RGB565 · 20 fps',
      'hero.shotAlt': 'Three Kingdoms Feud running in ZmaeeEmu',
      'hero.note': 'Real captured frame · scripted run at frame 75 · 0 failed calls',
      'about.title': 'What is a ZMAEE application?',
      'about.p1': 'ZMAEE applications pack native <strong>ARM/Thumb + MIPS16</strong> machine code into a <code>.app</code> container: a standard 392-byte (<code>0x188</code>) header is followed by executable code, shipped alongside companion resources such as <code>res/</code>, <code>data/</code>, resource packs and bitmap/icon files.',
      'about.p2': 'ZmaeeEmu maps the applet into guest memory, executes code from entry point <code>0x188</code>, and bridges platform behaviour slot by slot through the root API table and the Shell, file, display and image service vtables; the same core drives the desktop window, the RetroArch core and the browser build.',
      'flow.1title': 'ZMAEE platform',
      'flow.1sub': 'Feature-phone application environment',
      'flow.2title': '.app application',
      'flow.2sub': '392-byte header · ARM/Thumb + MIPS16 code · companion resources',
      'flow.3sub': 'Desktop window · RetroArch core · browser WebAssembly',
      'stats.1label': 'Packages tested',
      'stats.1sub': '164 booted · 139 with no failed calls across four runs',
      'stats.2label': 'Default screen',
      'stats.2sub': 'RGB565 output · 20 fps',
      'stats.3label': 'Frontends',
      'stats.3sub': 'Standalone · RetroArch · EmulatorJS',
      'stats.4label': 'Release packages',
      'stats.4sub': 'Desktop, libretro and browser artifacts',
      'features.title': 'Core features',
      'features.sub': 'Every layer follows the platform behaviour, from container parsing to display and saves.',
      'f1.title': '.app container parsing',
      'f1.desc': 'Validates the 392-byte header, reads applet metadata and the declared screen range; maps the payload so guest addresses equal file offsets and keeps the original header in guest memory.',
      'f2.title': 'ARM/Thumb + MIPS16 execution core',
      'f2.desc': 'The core supports ARMv4T, selected ARMv5TE extensions and a subset of little-endian MIPS16. It relocates MIPS16 applets and guest libraries and limits instructions per callback.',
      'f3.title': 'Platform service bridge',
      'f3.desc': 'Root API table and vtables for Shell, FileManager, Display, IImage, Surface and CBK: guest heap, UTF-8/UCS-2 conversion, string and math helpers, RNG, timers and callback records; unknown slots are recorded and counted, and no host DLL is loaded.',
      'f4.title': 'Layers and CJK text',
      'f4.desc': '16 layer slots, <code>Update</code> / <code>UpdateEx</code> region compositing, fills, lines and clipping, embedded 16 px Unicode glyphs for UCS-2 text, and blits with scaling, source cropping, mirror/rotate transforms and transparency.',
      'f5.title': 'Image decoding and bitmap pools',
      'f5.desc': 'Decodes PNG, JPEG, GIF, BMP and <code>ZMBM</code> resources from companion files or inline bytes into 64 pairs of guest-visible <code>IImage</code> / <code>IBitmap</code> objects with separate pixel buffers.',
      'f6.title': 'Filesystem and multi-frontend tooling',
      'f6.desc': 'A read-only resource tree overlaid by a writable save layer, with independent handle cursors flushed on drop or reset; the desktop window, libretro core and EmulatorJS wasm bundle share one core, alongside four diagnostic and regression tools.',
      'gallery.title': 'Application gallery',
      'gallery.sub': 'Selected captured frames; click to enlarge. See the compatibility guide for full per-title observations and repro scripts.',
      'gallery.trackAria': 'Application screenshots',
      'gallery.note': 'A screenshot proves that frame rendered; per-title status, visual defects and scripts are in',
      'gallery.link': 'the Game-Compatibility guide',
      'gallery.badge': 'frame 75 · 0 failed calls',
      'gallery.prev': 'Previous screen',
      'gallery.next': 'Next screen',
      'arch.title': 'Architecture',
      'arch.sub': 'The core stays platform-independent; each frontend owns its window, input and presentation.',
      'arch.f1': 'Desktop window frontend · minifb / mouse touch',
      'arch.f2': 'libretro core · RGB565 / RetroPad / pointer',
      'arch.f3': 'EmulatorJS WebAssembly core',
      'arch.f4': 'Diagnostics and regression tools',
      'arch.coreSub': 'Platform-independent emulator core',
      'chip.format': '.app container',
      'chip.machine': 'service dispatch',
      'chip.gfx': 'layers & text',
      'chip.image': 'decoding',
      'chip.fs': 'save overlay',
      'chip.cbk': 'resource packs',
      'qs.title': 'Quick start',
      'qs.sub': 'Three paths to run a .app application: the browser, the desktop or RetroArch.',
      'qs1.title': 'Play online',
      'qs1.s1': 'Open the play page and choose a local self-contained ZIP package (the .app and its companion resources with their original directory layout), or drop it onto the page.',
      'qs1.s2': 'EmulatorJS loads the ZmaeeEmu WebAssembly core; files are processed locally in the browser and never uploaded.',
      'qs1.code': 'play.html  ←  self-contained ZIP',
      'qs2.title': 'Run on the desktop',
      'qs2.s1': 'Grab the standalone build from Releases, or build and run from source:',
      'qs2.s2': 'Keep the .app and its companion resources in their original layout; hold the left mouse button to emulate touch and drag.',
      'qs3.title': 'RetroArch core',
      'qs3.s1': "Build the core and place zmaeeemu_libretro.info in RetroArch's info/ directory:",
      'qs3.s2': 'Rename the artifact to zmaeeemu_libretro.dll (.so on Linux, .dylib on macOS), put it in cores/, then load an unpacked .app as content.',
      'play.badge': 'No install · runs right in the browser',
      'play.title': 'Play ZMAEE applications in the browser',
      'play.desc': 'Pick a local self-contained ZIP package and EmulatorJS loads the ZmaeeEmu WebAssembly core in the browser: 240×320 RGB565 video, RetroPad and keyboard mapping, mouse/touch pointer. Files are never uploaded.',
      'play.button': '▶ Open the play page',
      'play.alt': 'Counter-Strike Storm running screenshot',
      'footer.blurb': 'A pure-Rust emulator for ZMAEE feature-phone applications. This site distributes no game data; use your own legally obtained .app files and companion resources.',
      'footer.project': 'Project',
      'footer.releases': 'Releases downloads',
      'footer.compat': 'Game compatibility',
      'footer.formats': '.app file formats',
      'footer.docs': 'Documentation',
      'footer.standalone': 'Standalone emulator',
      'footer.retro': 'RetroArch core',
      'footer.wasm': 'EmulatorJS core',
      'footer.arch': 'Architecture',
      'footer.community': 'Community',
      'footer.qq': 'QQ Group',
      'footer.license': 'BSD 3-Clause License © 2026 Aloys. Built with 🦀 Rust.',
      'footer.era': 'A tribute to the feature-phone mini-game era',
      'lightbox.aria': 'Screenshot preview',
      'lightbox.close': 'Close preview'
    }
  };

  /* ----------------------------------------------------------- gallery data */

  // Curated captures from docs/Game-Compatibility.md (frame 75 scripted run).
  var GAMES = [
    {
      zh: '跑跑卡丁', en: 'KartRider', img: 'images/00000001.png',
      zhNote: '继续、赛车升级与重置菜单可见',
      enNote: 'Continue, car-upgrade and reset-game menus visible'
    },
    {
      zh: '古墓寻秦', en: 'Tomb of Qin', img: 'images/000003e8.png',
      zhNote: '角色、场景与状态栏可见',
      enNote: 'Character, scene and status bar visible'
    },
    {
      zh: 'QQ 跑车', en: 'QQ Racing Car', img: 'images/00000400.png',
      zhNote: '场景与状态栏可见',
      enNote: 'Scene and status bar visible'
    },
    {
      zh: '雷霆战机', en: 'Thunder Fighter', img: 'images/00000409.png',
      zhNote: '进入飞行画面',
      enNote: 'Reaches the flight screen'
    },
    {
      zh: '反恐风暴', en: 'Counter-Strike Storm', img: 'images/00000434.png',
      zhNote: '战斗场景可见，含直升机与准星',
      enNote: 'Battle scene with helicopter and crosshair visible'
    },
    {
      zh: '火焰纹章', en: 'Fire Emblem', img: 'images/00000440.png',
      zhNote: '存档槽画面，槽位为空',
      enNote: 'Save-slot screen shows empty saves'
    },
    {
      zh: '猛男下楼', en: 'Macho Downstairs', img: 'images/00000501.png',
      zhNote: '角色、平台与生命值可见',
      enNote: 'Character, platforms and health visible'
    },
    {
      zh: '恶魔城', en: 'Castlevania', img: 'images/00000504.png',
      zhNote: '角色与地图可见，对话文字不完整',
      enNote: 'Character and map visible; dialogue text incomplete'
    },
    {
      zh: '三国情仇', en: 'Three Kingdoms Feud', img: 'images/00001b62.png',
      zhNote: '场景、角色与中文对话可见',
      enNote: 'Scene, characters and Chinese dialogue visible'
    },
    {
      zh: '合金弹头', en: 'Metal Slug', img: 'images/000005f9-240.png',
      zhNote: '任务简报可见，部分文字间距异常',
      enNote: 'Mission briefing visible; some text spacing is off'
    }
  ];

  /* -------------------------------------------------------------- state */

  var storageKey = 'zmaeeemu-site-lang';
  var currentLang = 'zh';

  var langButton = document.getElementById('lang-toggle');
  var metaDescription = document.querySelector('meta[name="description"]');
  var galleryTrack = document.getElementById('gallery-track');
  var galleryCount = document.getElementById('gallery-count');
  var galleryPrevious = document.getElementById('gallery-prev');
  var galleryNext = document.getElementById('gallery-next');
  var lightbox = document.getElementById('lightbox');
  var lightboxImage = document.getElementById('lightbox-img');
  var lightboxCaption = document.getElementById('lightbox-caption');
  var lightboxIndex = null;

  function has(object, key) {
    return Object.prototype.hasOwnProperty.call(object, key);
  }

  function prefersReducedMotion() {
    return Boolean(window.matchMedia && window.matchMedia('(prefers-reduced-motion: reduce)').matches);
  }

  function gameName(game, lang) {
    return lang === 'en' ? game.en : game.zh;
  }

  function gameNote(game, lang) {
    return lang === 'en' ? game.enNote : game.zhNote;
  }

  /* --------------------------------------------------------------- i18n */

  function updateLightbox(index) {
    if (!lightbox || index === null || !GAMES[index]) return;
    var game = GAMES[index];
    var name = gameName(game, currentLang);
    var note = gameNote(game, currentLang);
    lightboxImage.src = game.img;
    lightboxImage.alt = name + ' — ' + note;
    lightboxCaption.textContent = name + ' · ' + note;
  }

  function updateGalleryLanguage(lang, dict) {
    if (!galleryTrack) return;
    if (galleryPrevious) {
      galleryPrevious.setAttribute('aria-label', dict['gallery.prev']);
    }
    if (galleryNext) {
      galleryNext.setAttribute('aria-label', dict['gallery.next']);
    }
    galleryTrack.querySelectorAll('.gallery-card').forEach(function (card) {
      var game = GAMES[Number(card.getAttribute('data-index'))];
      if (!game) return;
      var name = gameName(game, lang);
      var note = gameNote(game, lang);
      var alt = lang === 'en' ? name + ' screenshot in ZmaeeEmu' : name + '在 ZmaeeEmu 中运行的截图';
      card.querySelector('img').alt = alt;
      card.querySelector('.gallery-name').textContent = name;
      card.querySelector('.gallery-note').textContent = note;
      card.querySelector('.gallery-badge').textContent = dict['gallery.badge'];
      card.setAttribute('aria-label', name + ' — ' + note);
    });
    if (lightbox && lightbox.open && lightboxIndex !== null) {
      updateLightbox(lightboxIndex);
    }
  }

  function applyLang(lang) {
    currentLang = lang === 'en' ? 'en' : 'zh';
    var dict = translations[currentLang];
    document.documentElement.lang = currentLang === 'zh' ? 'zh-CN' : 'en';

    document.querySelectorAll('[data-i18n]').forEach(function (element) {
      var key = element.getAttribute('data-i18n');
      if (has(dict, key)) element.innerHTML = dict[key];
    });
    document.querySelectorAll('[data-i18n-alt]').forEach(function (element) {
      var key = element.getAttribute('data-i18n-alt');
      if (has(dict, key)) element.setAttribute('alt', dict[key]);
    });
    document.querySelectorAll('[data-i18n-aria]').forEach(function (element) {
      var key = element.getAttribute('data-i18n-aria');
      if (has(dict, key)) element.setAttribute('aria-label', dict[key]);
    });

    document.title = dict['meta.title'];
    if (metaDescription) metaDescription.setAttribute('content', dict['meta.desc']);
    if (langButton) {
      langButton.textContent = currentLang === 'zh' ? 'EN' : '中';
      langButton.setAttribute('aria-label', currentLang === 'zh' ? 'Switch to English' : '切换到中文');
    }

    updateGalleryLanguage(currentLang, dict);

    try {
      localStorage.setItem(storageKey, currentLang);
    } catch (error) {
      // Language persistence is optional in restricted browsing contexts.
    }
  }

  /* ------------------------------------------------------------ gallery */

  function updateGalleryControls() {
    if (!galleryTrack || !galleryCount) return;
    var cards = Array.prototype.slice.call(galleryTrack.querySelectorAll('.gallery-card'));
    if (!cards.length) return;

    var left = galleryTrack.scrollLeft;
    var right = left + galleryTrack.clientWidth;
    var visible = cards.filter(function (card) {
      var center = card.offsetLeft + card.offsetWidth / 2;
      return center >= left - 1 && center <= right + 1;
    });
    if (visible.length) {
      var first = cards.indexOf(visible[0]) + 1;
      var last = cards.indexOf(visible[visible.length - 1]) + 1;
      galleryCount.textContent = (first === last ? String(first) : first + '–' + last) + ' / ' + cards.length;
    }
    if (galleryPrevious) {
      galleryPrevious.disabled = left <= 1;
    }
    if (galleryNext) {
      galleryNext.disabled = left + galleryTrack.clientWidth >= galleryTrack.scrollWidth - 1;
    }
  }

  function browseGallery(direction) {
    if (!galleryTrack) return;
    var step = Math.max(galleryTrack.clientWidth * 0.8, 240);
    galleryTrack.scrollBy({
      left: direction * step,
      behavior: prefersReducedMotion() ? 'auto' : 'smooth'
    });
  }

  function openLightbox(index) {
    lightboxIndex = index;
    if (!lightbox || typeof lightbox.showModal !== 'function') {
      window.open(GAMES[index].img, '_blank', 'noopener');
      return;
    }
    updateLightbox(index);
    lightbox.showModal();
  }

  function buildGallery() {
    if (!galleryTrack) return;
    var fragment = document.createDocumentFragment();
    GAMES.forEach(function (game, index) {
      var card = document.createElement('button');
      card.type = 'button';
      card.className = 'gallery-card';
      card.setAttribute('data-index', String(index));

      var shot = document.createElement('span');
      shot.className = 'gallery-shot';
      var image = document.createElement('img');
      image.src = game.img;
      image.alt = '';
      image.width = 240;
      image.height = 320;
      image.loading = 'lazy';
      image.draggable = false;
      var badge = document.createElement('span');
      badge.className = 'gallery-badge';
      shot.appendChild(image);
      shot.appendChild(badge);

      var body = document.createElement('span');
      body.className = 'gallery-body';
      var name = document.createElement('span');
      name.className = 'gallery-name';
      var note = document.createElement('span');
      note.className = 'gallery-note';
      body.appendChild(name);
      body.appendChild(note);

      card.appendChild(shot);
      card.appendChild(body);
      card.addEventListener('click', function () {
        openLightbox(index);
      });
      fragment.appendChild(card);
    });
    galleryTrack.appendChild(fragment);

    if (galleryPrevious) {
      galleryPrevious.addEventListener('click', function () {
        browseGallery(-1);
      });
    }
    if (galleryNext) {
      galleryNext.addEventListener('click', function () {
        browseGallery(1);
      });
    }
    galleryTrack.addEventListener('scroll', updateGalleryControls, { passive: true });
    galleryTrack.addEventListener('keydown', function (event) {
      if (event.key === 'ArrowLeft') {
        event.preventDefault();
        browseGallery(-1);
      } else if (event.key === 'ArrowRight') {
        event.preventDefault();
        browseGallery(1);
      } else if (event.key === 'Home') {
        event.preventDefault();
        galleryTrack.scrollTo({ left: 0, behavior: prefersReducedMotion() ? 'auto' : 'smooth' });
      } else if (event.key === 'End') {
        event.preventDefault();
        galleryTrack.scrollTo({
          left: galleryTrack.scrollWidth,
          behavior: prefersReducedMotion() ? 'auto' : 'smooth'
        });
      }
    });
    window.addEventListener('resize', updateGalleryControls);
    window.requestAnimationFrame(updateGalleryControls);
    if (document.fonts && document.fonts.ready) {
      document.fonts.ready.then(updateGalleryControls);
    }
  }

  function setupLightbox() {
    if (!lightbox) return;
    lightbox.addEventListener('close', function () {
      lightboxIndex = null;
    });
    lightbox.addEventListener('click', function (event) {
      if (event.target === lightbox) lightbox.close();
    });
  }

  /* ------------------------------------------------------------ counters */

  function animateCounter(element) {
    var target = parseInt(element.getAttribute('data-count'), 10) || 0;
    if (prefersReducedMotion()) {
      element.textContent = String(target);
      return;
    }
    var duration = 1100;
    var start = null;
    var finished = false;
    function finish() {
      if (finished) return;
      finished = true;
      element.textContent = String(target);
    }
    function frame(now) {
      if (finished) return;
      if (start === null) start = now;
      var progress = Math.min((now - start) / duration, 1);
      var eased = 1 - Math.pow(1 - progress, 3);
      element.textContent = String(Math.round(target * eased));
      if (progress < 1) {
        window.requestAnimationFrame(frame);
      } else {
        finish();
      }
    }
    window.requestAnimationFrame(frame);
    // Guarantees the final value even if animation frames are throttled.
    window.setTimeout(finish, duration + 250);
  }

  function setupCounters() {
    var counters = document.querySelectorAll('[data-count]');
    if (!counters.length) return;
    if (!('IntersectionObserver' in window) || prefersReducedMotion()) {
      counters.forEach(function (element) {
        element.textContent = element.getAttribute('data-count');
      });
      return;
    }
    counters.forEach(function (element) {
      element.textContent = '0';
    });
    var observer = new IntersectionObserver(function (entries) {
      entries.forEach(function (entry) {
        if (!entry.isIntersecting) return;
        observer.unobserve(entry.target);
        animateCounter(entry.target);
      });
    }, { threshold: 0.35 });
    counters.forEach(function (element) {
      observer.observe(element);
    });
  }

  /* -------------------------------------------------------------- reveal */

  function setupReveal() {
    var items = document.querySelectorAll('.reveal');
    if (!items.length) return;
    if (!('IntersectionObserver' in window) || prefersReducedMotion()) {
      items.forEach(function (element) {
        element.classList.add('visible');
      });
      return;
    }
    var observer = new IntersectionObserver(function (entries) {
      entries.forEach(function (entry) {
        if (!entry.isIntersecting) return;
        entry.target.classList.add('visible');
        observer.unobserve(entry.target);
      });
    }, { threshold: 0.12 });
    items.forEach(function (element) {
      observer.observe(element);
    });
  }

  /* ----------------------------------------------------------------- nav */

  function setupNav() {
    var burger = document.getElementById('nav-burger');
    var links = document.getElementById('nav-links');
    if (!burger || !links) return;

    function setOpen(open) {
      links.classList.toggle('open', open);
      burger.setAttribute('aria-expanded', open ? 'true' : 'false');
    }

    burger.addEventListener('click', function () {
      setOpen(!links.classList.contains('open'));
    });
    links.addEventListener('click', function (event) {
      if (event.target.tagName === 'A') setOpen(false);
    });
    document.addEventListener('keydown', function (event) {
      if (event.key === 'Escape') setOpen(false);
    });
    document.addEventListener('click', function (event) {
      if (!links.classList.contains('open')) return;
      if (event.target === burger || burger.contains(event.target)) return;
      if (links.contains(event.target)) return;
      setOpen(false);
    });
  }

  /* ---------------------------------------------------------------- boot */

  var savedLang = 'zh';
  try {
    savedLang = localStorage.getItem(storageKey) || 'zh';
  } catch (error) {
    savedLang = 'zh';
  }
  if (savedLang !== 'zh' && savedLang !== 'en') savedLang = 'zh';

  if (langButton) {
    langButton.addEventListener('click', function () {
      applyLang(currentLang === 'zh' ? 'en' : 'zh');
    });
  }

  setupNav();
  buildGallery();
  setupLightbox();
  setupReveal();
  setupCounters();
  applyLang(savedLang);
})();
