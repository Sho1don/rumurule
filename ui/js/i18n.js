// Interface translations: English is the source, Russian follows the reviewed sheet, and both use the same keys so a string can be checked against it.

const DICTIONARY = {
  en: {
    "dock.connect": "Connect",
    "dock.servers": "Servers",
    "dock.settings": "Settings",
    "dock.logs": "Logs",
    "dock.label": "Sections",

    "home.title": "Connection",
    "state.offline": "offline",
    "state.connecting": "connecting",
    "state.connected": "connected",
    "state.failed": "failed",
    "state.error": "error",
    "home.noServer": "No server selected",
    "home.addSubscription": "Add a subscription in the Servers tab.",
    "home.connect": "Connect",
    "home.disconnect": "Disconnect",
    "home.connecting": "Connecting…{percent}",
    "home.couldNotConnect": "Could not connect",
    "home.dismiss": "Dismiss",
    "home.connectingAria": "Connecting",
    "home.localProxy":
      "Local proxy: SOCKS 127.0.0.1:10808<br>HTTP 127.0.0.1:10809",
    "home.serverFallback": "Server {id}",

    "servers.title": "Servers",
    "servers.count": "{count} saved",
    "servers.empty": "No servers yet – add a link or a subscription.",
    "servers.add": "Add",
    "servers.placeholder": "https://…/subscription or vless://…",
    "servers.savedGroup": "Saved servers",
    "servers.emptyGroup": "No servers in this subscription.",
    "servers.selected": "Selected",
    "servers.pinned": "Pinned",
    "servers.live": "Live",
    "servers.bypass": "Bypass node",
    "servers.options": "Server options",
    "servers.pingAll": "Test every server",
    "servers.refresh": "Refresh subscription",
    "servers.subOptions": "Subscription options",
    "servers.imported": "source imported",

    "ping.ms": "{ms} ms",
    "ping.fail": "fail",
    "ping.udp": "udp",
    "ping.udpHint": "Hysteria is UDP-based; TCP and proxy probes are not applicable, ICMP still works.",
    "ping.pending": "…",
    "ping.measure": "Measure {kind} latency",
    "units.mb": "MB",
    "units.gb": "GB",
    "units.tb": "TB",
    "subs.expired": "expired",

    "check.checking": "Checking this server…",
    "check.ok": "Works through the tunnel",
    "check.barely": "Works, but barely",
    "check.unreachable": "Not reachable",
    "check.unreachableReason": "Not reachable: {reason}",
    "check.failed": "Server check failed",
    "check.overlay": "Checking servers",

    "menu.testPing": "Test ping",
    "menu.rename": "Rename",
    "menu.pin": "Pin to top",
    "menu.unpin": "Unpin",
    "menu.remove": "Remove",
    "menu.refresh": "Refresh",
    "modal.renameServer": "Rename server",
    "modal.serverName": "Server name",
    "modal.renameSub": "Rename subscription",
    "modal.subName": "Subscription name",
    "modal.name": "Name",
    "modal.cancel": "Cancel",
    "modal.save": "Save",

    "settings.title": "Settings",
    "settings.subtitle": "device & network",
    "settings.language": "Language",
    "settings.theme": "Theme",
    "settings.about": "About",
    "settings.aboutHint": "Version and device details",
    "about.title": "About RumuRule",
    "about.device": "Device",
    "about.system": "System",
    "about.kernel": "Kernel",
    "about.hwid": "HWID",
    "about.github": "Open on GitHub",
    "about.license": "Open source under AGPL-3.0.",
    "update.title": "Update available",
    "update.text": "RumuRule {version} is available to download.",
    "update.later": "Later",
    "update.download": "Download",
    "theme.system": "System",
    "theme.light": "Light",
    "theme.dark": "Dark",
    "settings.hwid": "HWID",
    "settings.hwidHint": "Panels may bind the subscription to one device.",
    "settings.reset": "Reset",
    "settings.tunnel": "Tunnel",
    "settings.checking": "checking…",
    "settings.ready": "ready",
    "settings.helperMissing": "helper missing",
    "settings.polkitMissing": "polkit missing",
    "settings.unavailable": "unavailable",
    "settings.tun": "TUN",
    "settings.tunHint": "Route every application through the server.",
    "settings.health": "Server health",
    "settings.healthHint":
      "Probe every server through the tunnel. The marks appear in Servers.",
    "settings.checkAll": "Check all",
    "settings.systemProxy": "System proxy",
    "settings.systemProxyHint":
      "Point desktop apps at 127.0.0.1:10809 while connected.",
    "settings.restored": "Previous settings are restored on disconnect.",
    "settings.showAddresses": "Show server addresses",
    "settings.showAddressesHint":
      "Reveal IP endpoints in the list and on the status tab.",
    "settings.developer": "Developer mode",
    "settings.developerHint":
      "Show local proxy endpoints and other diagnostics for checking the tunnel.",
    "settings.developerNote":
      "Diagnostics such as the local proxy endpoints are visible.",
    "settings.split": "Split tunneling",
    "settings.splitHint":
      "Applied to the next connection. geosite:, geoip:, full:, domain: and regexp: are native matchers.",
    "settings.off": "off",
    "settings.mode": "Mode",
    "settings.splitOff": "Off – everything through the tunnel",
    "settings.splitBypass": "Bypass – the list skips the tunnel",
    "settings.splitOnly": "Only – the list uses the tunnel",
    "settings.splitBypassShort": "Bypass",
    "settings.splitOnlyShort": "Only",
    "settings.splitEntries": "Domains, IPs and subnets",
    "settings.splitPlaceholder":
      "one entry per line\nexample.com\n10.0.0.0/8\ngeosite:category-ru",
    "settings.presetRu": "Russia direct",
    "settings.presetPrivate": "Private networks",
    "settings.ping": "Ping",
    "settings.pingMethod": "Ping method",
    "settings.pingProxy": "Via proxy",
    "settings.pingProxyHint": "Download the test URL through the server.",
    "settings.pingTcpHint": "Direct TCP handshake with the server port.",
    "settings.pingIcmpHint": "System ping to the server host.",
    "settings.pingMode": "Mode",
    "settings.pingDefault": "Default",
    "settings.pingDouble": "Double",
    "settings.pingKeepalive": "Keep-alive",
    "settings.testUrl": "Test URL",
    "settings.core": "Core",
    "settings.xrayNotFound": "Xray not found",
    "settings.apps": "Apps",
    "settings.appsHint": "Which apps use the tunnel",
    "subpage.back": "Back",
    "apps.title": "Apps",
    "apps.modeOff": "Off",
    "apps.modeOn": "On",
    "apps.modeBypass": "Bypass",
    "apps.descOn":
      "Only the selected apps use the tunnel; the rest connect directly.",
    "apps.descBypass":
      "The selected apps connect directly; every other app uses the tunnel.",
    "apps.applyNext": "Applied on the next connection.",
    "apps.searchPlaceholder": "Search apps",
    "apps.loading": "Loading apps…",
    "apps.empty": "No apps found.",
    "apps.loadError": "Could not read the app list.",
    "apps.installed": "{count} installed",
    "apps.selectedCount": "{count} selected",
    "apps.done": "Done",

    "logs.title": "Xray log",
    "logs.ports": "socks 10808 · http 10809",

    "error.notResponding": "Server is not responding – try another one.",
    "error.cancelled": "Connection cancelled.",
    "error.timeout": "Connection timed out.",
    "error.unreachable": "Network is unreachable.",
    "error.noHelper": "The tunnel helper is not installed.",
    "notice.lost": "Connection lost ({mode}) – settings restored",

    "welcome.title": "Hello",
    "welcome.text":
      "The tunnel needs admin rights; the window itself does not. Set it up once and connecting never asks for a password again.",
    "welcome.oneTime":
      "<strong>One time.</strong> The helper, the polkit action and a rule for your user are installed together.",
    "welcome.separate":
      "<strong>Still separate.</strong> Only the tunnel helper runs as root; the interface stays yours.",
    "welcome.reversible":
      "<strong>Reversible.</strong> Delete two files from /usr/lib/rumurule and /usr/share/polkit-1 to undo it.",
    "welcome.later": "Later",
    "welcome.setup": "Set up once",
    "welcome.waiting": "Waiting for approval…",
    "welcome.password": "The system will ask for your password once.",
    "welcome.installed": "Installed. The tunnel will start without a prompt.",
    "welcome.ready": "Ready",
    "welcome.pkexecMissing": "pkexec is missing: install polkit to use the tunnel.",
    "welcome.xrayMissing": "The Xray binary is missing; the tunnel cannot start.",
    "welcome.alreadySetUp": "Already set up. Run it again to update the helper.",

    "tray.disconnected": "Disconnected",
    "tray.connectedTun": "Connected – TUN",
    "tray.connectedProxy": "Connected – proxy",
    "tray.open": "Open RumuRule",
    "tray.disconnect": "Disconnect",
    "tray.quit": "Quit",
  },

  ru: {
    "dock.connect": "Подключение",
    "dock.servers": "Серверы",
    "dock.settings": "Настройки",
    "dock.logs": "Журнал",
    "dock.label": "Разделы",

    "home.title": "Подключение",
    "state.offline": "офлайн",
    "state.connecting": "подключение…",
    "state.connected": "подключено",
    "state.failed": "ошибка",
    "state.error": "ошибка",
    "home.noServer": "Сервер не выбран",
    "home.addSubscription": "Добавьте подписку во вкладке «Серверы».",
    "home.connect": "Подключить",
    "home.disconnect": "Отключить",
    "home.connecting": "Подключение…{percent}",
    "home.couldNotConnect": "Не удалось подключиться",
    "home.dismiss": "Закрыть",
    "home.connectingAria": "Подключение",
    "home.localProxy":
      "Локальный прокси: SOCKS 127.0.0.1:10808<br>HTTP 127.0.0.1:10809",
    "home.serverFallback": "Сервер {id}",

    "servers.title": "Серверы",
    "servers.count": "Сохранено: {count}",
    "servers.empty": "Пока нет серверов – добавьте ссылку или подписку.",
    "servers.add": "Добавить",
    "servers.placeholder": "https://…/подписка или vless://…",
    "servers.savedGroup": "Сохранённые серверы",
    "servers.emptyGroup": "В этой подписке нет серверов.",
    "servers.selected": "Выбран",
    "servers.pinned": "Закреплён",
    "servers.live": "Активен",
    "servers.bypass": "Обходной сервер",
    "servers.options": "Действия с сервером",
    "servers.pingAll": "Проверить все серверы",
    "servers.refresh": "Обновить подписку",
    "servers.subOptions": "Действия с подпиской",
    "servers.imported": "источник добавлен",

    "ping.ms": "{ms} мс",
    "ping.fail": "fail",
    "ping.udp": "udp",
    "ping.udpHint": "Hysteria работает по UDP; TCP- и прокси-проба не подходят, ICMP по-прежнему работает.",
    "ping.pending": "…",
    "ping.measure": "Измерить задержку {kind}",
    "units.mb": "МБ",
    "units.gb": "ГБ",
    "units.tb": "ТБ",
    "subs.expired": "истекла",

    "check.checking": "Проверяем сервер…",
    "check.ok": "Работает через туннель",
    "check.barely": "Работает, но слабовато",
    "check.unreachable": "Недоступен",
    "check.unreachableReason": "Не достучаться: {reason}",
    "check.failed": "Проверка серверов не удалась",
    "check.overlay": "Проверяем сервера...",

    "menu.testPing": "Проверить пинг",
    "menu.rename": "Переименовать",
    "menu.pin": "Закрепить",
    "menu.unpin": "Открепить",
    "menu.remove": "Удалить",
    "menu.refresh": "Обновить",
    "modal.renameServer": "Переименовать сервер",
    "modal.serverName": "Название сервера",
    "modal.renameSub": "Переименовать подписку",
    "modal.subName": "Название подписки",
    "modal.name": "Название",
    "modal.cancel": "Отмена",
    "modal.save": "Сохранить",

    "settings.title": "Настройки",
    "settings.subtitle": "устройство и сеть",
    "settings.language": "Язык",
    "settings.theme": "Тема",
    "settings.about": "О приложении",
    "settings.aboutHint": "Версия и данные устройства",
    "about.title": "О RumuRule",
    "about.device": "Устройство",
    "about.system": "Система",
    "about.kernel": "Ядро",
    "about.hwid": "HWID",
    "about.github": "Открыть на GitHub",
    "about.license": "Открытый исходный код, AGPL-3.0.",
    "update.title": "Доступно обновление",
    "update.text": "Доступна версия RumuRule {version}.",
    "update.later": "Позже",
    "update.download": "Скачать",
    "theme.system": "Система",
    "theme.light": "Светлая",
    "theme.dark": "Тёмная",
    "settings.hwid": "HWID",
    "settings.hwidHint": "Панели могут привязывать подписку к одному устройству.",
    "settings.reset": "Сбросить",
    "settings.tunnel": "Туннель",
    "settings.checking": "проверка…",
    "settings.ready": "готово",
    "settings.helperMissing": "нет helper",
    "settings.polkitMissing": "нет polkit",
    "settings.unavailable": "недоступно",
    "settings.tun": "TUN",
    "settings.tunHint": "Направлять все приложения через сервер.",
    "settings.health": "Доступность серверов",
    "settings.healthHint":
      "Проверять каждый сервер через туннель. Отметки появятся в «Серверах».",
    "settings.checkAll": "Проверить все",
    "settings.systemProxy": "Системный прокси",
    "settings.systemProxyHint":
      "Направлять приложения на 127.0.0.1:10809, пока включено.",
    "settings.restored": "При отключении прежние настройки восстанавливаются.",
    "settings.showAddresses": "Показывать адреса серверов",
    "settings.showAddressesHint":
      "Показывать IP-адреса в списке и на вкладке подключения.",
    "settings.developer": "Режим разработчика",
    "settings.developerHint":
      "Показывать локальные прокси-порты и другую диагностику туннеля.",
    "settings.developerNote":
      "Диагностика (например, локальные прокси-порты) видна.",
    "settings.split": "Сплит-туннелирование",
    "settings.splitHint":
      "Применяется к следующему подключению. geosite:, geoip:, full:, domain: и regexp: – штатные матчеры.",
    "settings.off": "выкл",
    "settings.mode": "Режим",
    "settings.splitOff": "Выкл. – всё через туннель",
    "settings.splitBypass": "Обход – список идёт мимо туннеля",
    "settings.splitOnly": "Только – список идёт через туннель",
    "settings.splitBypassShort": "Обход",
    "settings.splitOnlyShort": "Только",
    "settings.splitEntries": "Домены, IP и подсети",
    "settings.splitPlaceholder":
      "одна запись на строку\nexample.com\n10.0.0.0/8\ngeosite:category-ru",
    "settings.presetRu": "Россия напрямую",
    "settings.presetPrivate": "Локальные сети",
    "settings.ping": "Пинг",
    "settings.pingMethod": "Способ пинга",
    "settings.pingProxy": "Через прокси",
    "settings.pingProxyHint": "Скачать тестовый URL через сервер.",
    "settings.pingTcpHint": "Прямое TCP-соединение с портом сервера.",
    "settings.pingIcmpHint": "Системный ping до хоста сервера.",
    "settings.pingMode": "Режим",
    "settings.pingDefault": "Обычный",
    "settings.pingDouble": "Двойной",
    "settings.pingKeepalive": "Keep-alive",
    "settings.testUrl": "Тестовый URL",
    "settings.core": "Ядро",
    "settings.xrayNotFound": "Xray не найден",
    "settings.apps": "Приложения",
    "settings.appsHint": "Какие приложения идут через туннель",
    "subpage.back": "Назад",
    "apps.title": "Приложения",
    "apps.modeOff": "Выкл",
    "apps.modeOn": "Вкл",
    "apps.modeBypass": "Обход",
    "apps.descOn":
      "Только выбранные приложения используют туннель, остальные подключаются напрямую.",
    "apps.descBypass":
      "Выбранные приложения подключаются напрямую, остальные используют туннель.",
    "apps.applyNext": "Применяется при следующем подключении.",
    "apps.searchPlaceholder": "Поиск приложений",
    "apps.loading": "Загружаем приложения…",
    "apps.empty": "Приложения не найдены.",
    "apps.loadError": "Не удалось получить список приложений.",
    "apps.installed": "Установлено: {count}",
    "apps.selectedCount": "Выбрано: {count}",
    "apps.done": "Готово",

    "logs.title": "Журнал Xray",
    "logs.ports": "socks 10808 · http 10809",

    "error.notResponding": "Сервер не отвечает – попробуйте другой.",
    "error.cancelled": "Подключение отменено.",
    "error.timeout": "Время подключения истекло.",
    "error.unreachable": "Сеть недоступна.",
    "error.noHelper": "Помощник туннеля не установлен.",
    "notice.lost": "Соединение потеряно ({mode}) – настройки восстановлены",

    "welcome.title": "Привет",
    "welcome.text":
      "Туннелю нужны права администратора, окну – нет. Настройте один раз, и приложение больше не будет спрашивать пароль.",
    "welcome.oneTime":
      "<strong>Один раз.</strong> Помощник, действие polkit и правило для вашего пользователя устанавливаются вместе.",
    "welcome.separate":
      "<strong>Всё равно раздельно.</strong> От root работает только помощник туннеля; интерфейс остаётся вашим.",
    "welcome.reversible":
      "<strong>Обратимо.</strong> Удалите два файла из /usr/lib/rumurule и /usr/share/polkit-1, чтобы отменить.",
    "welcome.later": "Позже",
    "welcome.setup": "Настроить",
    "welcome.waiting": "Ждём подтверждения…",
    "welcome.password": "Система один раз попросит пароль.",
    "welcome.installed": "Установлено. Туннель будет запускаться без запроса.",
    "welcome.ready": "Готово",
    "welcome.pkexecMissing": "Нет pkexec: установите polkit, чтобы использовать туннель.",
    "welcome.xrayMissing": "Не найден бинарник Xray; туннель не запустится.",
    "welcome.alreadySetUp": "Уже настроено. Запустите ещё раз, чтобы обновить помощник.",

    "tray.disconnected": "Не подключено",
    "tray.connectedTun": "Подключено – TUN",
    "tray.connectedProxy": "Подключено – прокси",
    "tray.open": "Открыть RumuRule",
    "tray.disconnect": "Отключить",
    "tray.quit": "Выход",
  },
};

export const LOCALE_KEY = "rumurule.locale";

function systemLocale() {
  const tag = navigator.language || "en";
  return tag.toLowerCase().startsWith("ru") ? "ru" : "en";
}

function loadLocale() {
  try {
    const saved = localStorage.getItem(LOCALE_KEY);
    if (saved === "ru" || saved === "en") return saved;
  } catch {
    // Storage can be disabled; the system locale still picks a language.
  }
  return systemLocale();
}

let locale = loadLocale();

export function currentLocale() {
  return locale;
}

/** Look up a key, then fill `{name}` placeholders. */
export function t(key, vars) {
  let text = DICTIONARY[locale]?.[key] ?? DICTIONARY.en[key] ?? key;
  if (vars) {
    for (const [name, value] of Object.entries(vars)) {
      text = text.split(`{${name}}`).join(String(value));
    }
  }
  return text;
}

/** Russian needs three forms for a counted noun. */
function pluralRu(count, one, few, many) {
  const mod10 = count % 10;
  const mod100 = count % 100;
  if (mod10 === 1 && mod100 !== 11) return one;
  if (mod10 >= 2 && mod10 <= 4 && (mod100 < 12 || mod100 > 14)) return few;
  return many;
}

/** "3 saved" / "Сохранено: 3 сервера" with the count agreeing in Russian. */
export function savedCount(count) {
  const base = t("servers.count", { count });
  if (locale === "en") return base;
  return `${base} ${pluralRu(count, "сервер", "сервера", "серверов")}`;
}

/** "34 days left" / "осталось 34 дня", with the Russian plural. */
export function daysLeftText(days) {
  if (days <= 0) return t("subs.expired");
  if (locale === "en") return days === 1 ? "1 day left" : `${days} days left`;
  return `осталось ${days} ${pluralRu(days, "день", "дня", "дней")}`;
}

/** Rewrites the text, titles, hints and placeholders marked in the markup. */
export function applyI18n(root = document) {
  for (const node of root.querySelectorAll("[data-i18n]")) {
    node.textContent = t(node.dataset.i18n);
  }
  for (const node of root.querySelectorAll("[data-i18n-html]")) {
    node.innerHTML = t(node.dataset.i18nHtml);
  }
  for (const node of root.querySelectorAll("[data-i18n-title]")) {
    node.title = t(node.dataset.i18nTitle);
  }
  for (const node of root.querySelectorAll("[data-i18n-placeholder]")) {
    node.placeholder = t(node.dataset.i18nPlaceholder);
  }
  for (const node of root.querySelectorAll("[data-i18n-aria]")) {
    node.setAttribute("aria-label", t(node.dataset.i18nAria));
  }
  document.documentElement.lang = locale;
}

/** Switch the language, repaint every marked node and let the modules redraw. */
export function setLocale(next, { persist = true } = {}) {
  locale = next === "ru" ? "ru" : "en";
  if (persist) {
    try {
      localStorage.setItem(LOCALE_KEY, locale);
    } catch {
      // The switch still works; the choice lasts until the window closes.
    }
  }
  applyI18n();
  document.dispatchEvent(new CustomEvent("rumurule:locale", { detail: locale }));
  return locale;
}

/** Translate the page before the first paint of the app. */
export function initI18n() {
  applyI18n();
}
