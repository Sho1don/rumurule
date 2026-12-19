// Rendering of the grouped server list.

import { daysLeftText, savedCount, t } from "./i18n.js";

const countLabel = document.querySelector("#count");
const serversRoot = document.querySelector("#servers");
const serversEmpty = document.querySelector("#servers-empty");

const ICONS = {
  refresh: `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor"
    stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
    <path d="M20 11a8 8 0 1 0-2.3 5.7"></path>
    <path d="M20 5v6h-6"></path>
  </svg>`,
  ping: `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor"
    stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
    <path d="M3 12h3l2.5-6 4 12L15 12h6"></path>
  </svg>`,
  more: `<svg viewBox="0 0 24 24" fill="currentColor" stroke="none">
    <circle cx="12" cy="5" r="1.7"></circle>
    <circle cx="12" cy="12" r="1.7"></circle>
    <circle cx="12" cy="19" r="1.7"></circle>
  </svg>`,
  chevron: `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor"
    stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
    <path d="M6 9l6 6 6-6"></path>
  </svg>`,
  star: `<svg viewBox="0 0 24 24" fill="currentColor" stroke="none">
    <path d="M12 2.7l2.8 5.7 6.3.9-4.5 4.4 1 6.3-5.6-3-5.6 3 1-6.3L2.9 9.3l6.3-.9L12 2.7z"></path>
  </svg>`,
  pin: `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor"
    stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
    <path d="M9 4h6l-1 6 3 3H7l3-3-1-6z"></path>
    <path d="M12 13v7"></path>
  </svg>`,
  check: `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor"
    stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round">
    <path d="M4.5 12.5 9.5 17.5 19.5 6.5"></path>
  </svg>`,
  ok: `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor"
    stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round">
    <path d="M4.5 12.5 9.5 17.5 19.5 6.5"></path>
  </svg>`,
  dead: `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor"
    stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round">
    <path d="M6.5 6.5l11 11"></path>
    <path d="M17.5 6.5l-11 11"></path>
  </svg>`,
  barely: `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor"
    stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
    <path d="M9.3 9.2a2.7 2.7 0 1 1 3.9 2.4c-.8.4-1.2 1-1.2 1.9v.5"></path>
    <path d="M12 17.6v.1"></path>
  </svg>`,
  checking: `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor"
    stroke-width="2.2" stroke-linecap="round">
    <circle cx="12" cy="12" r="8" opacity="0.25"></circle>
    <path d="M20 12a8 8 0 0 0-8-8"></path>
  </svg>`,
};

function el(tag, className, text) {
  const node = document.createElement(tag);
  if (className) node.className = className;
  if (text !== undefined) node.textContent = text;
  return node;
}

// Protocol, security and transport; the endpoint stays hidden unless asked.
function describe(profile, showAddress) {
  const parts = [profile.protocol.toUpperCase()];
  if (profile.security && profile.security !== "none") parts.push(profile.security.toUpperCase());
  if (profile.network && profile.network !== "tcp") parts.push(profile.network);
  if (showAddress) parts.push(`${profile.server}:${profile.port}`);
  return parts.join(" · ");
}

export function pingLabel(state) {
  if (!state) return "–";
  if (state.skipped) return t("ping.udp");
  if (state.pending) return t("ping.pending");
  if (state.ms !== undefined) return t("ping.ms", { ms: state.ms });
  return t("ping.fail");
}

export function pingTone(state) {
  if (!state) return "idle";
  if (state.skipped) return "idle";
  if (state.pending) return "pending";
  if (state.ms !== undefined) {
    if (state.ms < 200) return "fast";
    if (state.ms < 500) return "ok";
    return "slow";
  }
  return "fail";
}

function iconButton(action, icon, title, { id, subscription, danger = false } = {}) {
  const button = el("button", danger ? "icon-button danger" : "icon-button");
  button.type = "button";
  button.dataset.action = action;
  if (id) button.dataset.id = id;
  if (subscription !== undefined) button.dataset.subscription = subscription;
  button.title = title;
  button.setAttribute("aria-label", title);
  button.innerHTML = ICONS[icon];
  return button;
}

function checkMark(entry, checks) {
  const check = checks.get(entry.id);
  if (!check) return null;
  const mark = el("span", "check-mark");
  mark.dataset.state = check.state;
  mark.dataset.checkId = entry.id;
  mark.innerHTML = ICONS[check.state] ?? ICONS.checking;
  mark.title = checkTitle(check);
  return mark;
}

function checkTitle(check) {
  if (check.state === "checking") return t("check.checking");
  if (check.state === "ok") return t("check.ok");
  if (check.state === "barely") {
    const ms = check.ms !== undefined ? ` (${t("ping.ms", { ms: check.ms })})` : "";
    return `${check.reason ?? t("check.barely")}${ms}`;
  }
  return check.reason
    ? t("check.unreachableReason", { reason: check.reason })
    : t("check.unreachable");
}

function pingButton(entry, pings) {
  const state = pings.get(entry.id);
  const button = el("button", "ping", pingLabel(state));
  button.type = "button";
  button.dataset.action = "ping";
  button.dataset.pingId = entry.id;
  button.dataset.state = pingTone(state);
  button.title = state?.skipped
    ? t("ping.udpHint")
    : (state?.error ?? t("ping.measure", { kind: "TCP" }));
  return button;
}

function serverItem(entry, running, connectedId, selectedId, pings, checks, showAddress) {
  const active = running && connectedId === entry.id;
  const selected = entry.id === selectedId;
  const item = el("li", "item");
  item.dataset.id = entry.id;
  item.dataset.active = String(active);
  item.dataset.selected = String(selected);
  item.dataset.pinned = String(entry.pinned === true);

  const main = el("div", "item-main");
  const title = el("span", "item-title-row");
  if (selected) {
    // A check makes the current pick obvious even at a glance.
    const check = el("span", "item-check");
    check.innerHTML = ICONS.check;
    check.title = t("servers.selected");
    title.append(check);
  }
  if (entry.pinned) {
    const pin = el("span", "pin-mark");
    pin.innerHTML = ICONS.pin;
    pin.title = t("servers.pinned");
    title.append(pin);
  }
  // Bypass nodes carry a star in the panel; draw it as an icon and keep the text label clean.
  const full = nameOf(entry);
  const flag = full.match(FLAG)?.[0] ?? "";
  const rest = full.slice(flag.length).replace(/^[\u2B50\u2605]\s*/u, "");
  const label = el("span", "item-title");
  if (flag) label.append(flag);
  if (STAR.test(full)) {
    const star = el("span", "star-mark");
    star.innerHTML = ICONS.star;
    star.title = t("servers.bypass");
    label.append(star);
  }
  label.append(rest);
  title.append(label);
  if (active) title.append(el("span", "item-live", t("servers.live")));
  main.append(title, el("span", "item-meta", describe(entry.profile, showAddress)));

  const buttons = el("div", "item-actions");
  const mark = checkMark(entry, checks);
  if (mark) buttons.append(mark);
  buttons.append(
    pingButton(entry, pings),
    iconButton("entry-menu", "more", t("servers.options"), { id: entry.id }),
  );

  item.append(main, buttons);
  return item;
}

// Regional indicators, tags, variation selectors and joiners of a flag emoji.
const FLAG = /^[\u{1F1E6}-\u{1F1FF}\u{1F3F4}\u{E0020}-\u{E007F}\u{FE0F}\u{200D}]+/u;
// Starred nodes are bypass nodes and sort above the plain ones.
const STAR = /[\u2B50\u2605]/u;

function nameOf(entry) {
  return entry.profile.name || t("home.serverFallback", { id: entry.id.slice(0, 6) });
}

// Name without the leading flag, so countries compare alphabetically.
function countryKey(entry) {
  return nameOf(entry).replace(FLAG, "").trim();
}

// Flag's regional indicators as ISO letters (🇪🇪 → EE): sorting by these follows the flags, not the translated names.
function flagCode(entry) {
  const match = nameOf(entry).match(/^[\u{1F1E6}-\u{1F1FF}]{2}/u);
  if (!match) return null;
  return [...match[0]]
    .map((char) => String.fromCharCode(char.codePointAt(0) - 0x1f1e6 + 65))
    .join("");
}

function sortRank(entry) {
  if (entry.pinned) return 0;
  return STAR.test(nameOf(entry)) ? 1 : 2;
}

function serverList(entries, running, connectedId, selectedId, pings, checks, showAddress) {
  const list = el("ul", "list");
  // Pinned first in subscription order, then starred nodes, then countries alphabetically; Array#sort is stable, so equal ranks keep their order.
  const ordered = [...entries].sort((a, b) => {
    const byRank = sortRank(a) - sortRank(b);
    if (byRank !== 0 || sortRank(a) === 0) return byRank;
    const codeA = flagCode(a);
    const codeB = flagCode(b);
    if (codeA && codeB && codeA !== codeB) return codeA.localeCompare(codeB, "en");
    if (codeA && !codeB) return -1;
    if (!codeA && codeB) return 1;
    return countryKey(a).localeCompare(countryKey(b), "ru");
  });
  for (const entry of ordered) {
    list.append(serverItem(entry, running, connectedId, selectedId, pings, checks, showAddress));
  }
  return list;
}

function formatBytes(bytes) {
  const gb = bytes / 1024 ** 3;
  if (gb >= 1024) {
    const tb = gb / 1024;
    return `${Number(tb.toFixed(1))} ${t("units.tb")}`;
  }
  if (gb >= 1) {
    const value = gb >= 10 ? Math.round(gb) : Number(gb.toFixed(1));
    return `${value} ${t("units.gb")}`;
  }
  return `${Math.max(1, Math.round(bytes / 1024 ** 2))} ${t("units.mb")}`;
}

// Used left, total right, fill bar between and expiry underneath, like Happ's status line.
function usageBlock(subscription) {
  if (!subscription) return null;
  const total = subscription.limit;
  const used = subscription.used;
  const expire = subscription.expire;
  const hasLimit = total !== null && total !== undefined;
  if (!hasLimit && (expire === null || expire === undefined)) return null;

  const wrap = el("span", "group-usage");

  if (hasLimit) {
    const unlimited = total === 0;
    const row = el("span", "group-usage-row");
    if (unlimited) {
      row.append(
        el(
          "span",
          "group-usage-value",
          used === null || used === undefined ? "∞" : `${formatBytes(used)} / ∞`,
        ),
      );
    } else {
      row.append(
        el(
          "span",
          "group-usage-value",
          formatBytes(used === null || used === undefined ? 0 : used),
        ),
      );
      const track = el("span", "group-usage-track");
      const fill = el("span", "group-usage-fill");
      const ratio = used ? Math.min(1, used / total) : 0;
      fill.style.width = `${used ? Math.max(3, ratio * 100) : 0}%`;
      track.append(fill);
      row.append(track, el("span", "group-usage-value", formatBytes(total)));
    }
    wrap.append(row);
  }

  if (expire !== null && expire !== undefined) {
    const days = Math.ceil((expire * 1000 - Date.now()) / 86_400_000);
    wrap.append(el("span", "group-usage-note", daysLeftText(days)));
  }
  return wrap;
}

function noticeBlock(subscription) {
  const notice = subscription?.notice;
  if (!notice) return null;
  const text = notice.text;
  const button = notice.buttonText && notice.buttonLink ? notice : null;
  const announce = notice.announce;
  if (!text && !button && !announce) return null;

  const wrap = el("div", "subs-notice-wrap");

  if (text || button) {
    const card = el("div", "subs-notice");
    if (notice.color) card.dataset.color = notice.color;
    if (text) card.append(el("p", "subs-notice-text", text));
    if (button) {
      const action = el("button", "subs-notice-button", button.buttonText);
      action.type = "button";
      action.dataset.action = "open-link";
      action.dataset.link = button.buttonLink;
      card.append(action);
    }
    wrap.append(card);
  }

  if (announce) wrap.append(el("p", "subs-announce", announce));
  return wrap;
}

function groupHeader({ target, title, subtitle, count, collapsed, subscription }) {
  const header = el("div", "group-header");

  const toggle = el("button", "group-toggle");
  toggle.type = "button";
  toggle.dataset.action = "collapse";
  toggle.dataset.target = target;
  toggle.setAttribute("aria-expanded", String(!collapsed));
  const chevron = el("span", "group-chevron");
  chevron.innerHTML = ICONS.chevron;

  const text = el("span", "group-text");
  text.append(el("span", "group-title", title));

  toggle.append(chevron, text, el("span", "group-count", String(count)));
  if (subtitle) toggle.title = subtitle;

  const actions = el("div", "group-actions");
  actions.append(iconButton("ping-all", "ping", t("servers.pingAll"), { subscription: target }));
  if (subscription) {
    actions.append(
      iconButton("refresh", "refresh", t("servers.refresh"), { subscription: target }),
      iconButton("sub-menu", "more", t("servers.subOptions"), { subscription: target }),
    );
  }

  header.append(toggle, actions);
  return header;
}

export function renderServers(
  entries,
  subscriptions,
  running,
  connectedId,
  selectedId,
  pings,
  checks,
  collapsed,
  showAddress,
) {
  serversRoot.textContent = "";
  countLabel.textContent = savedCount(entries.length);
  serversEmpty.hidden = entries.length > 0;

  const grouped = new Map(subscriptions.map((subscription) => [subscription.id, []]));
  const standalone = [];
  for (const entry of entries) {
    if (entry.subscription && grouped.has(entry.subscription)) {
      grouped.get(entry.subscription).push(entry);
    } else {
      standalone.push(entry);
    }
  }

  for (const subscription of subscriptions) {
    const members = grouped.get(subscription.id);
    const isCollapsed = collapsed.has(subscription.id);
    const group = el("section", "group");
    group.dataset.subscription = subscription.id;
    group.dataset.collapsed = String(isCollapsed);
    // The status bar spans the whole block, centred above its name.
    const usage = usageBlock(subscription);
    if (usage) group.append(usage);
    group.append(
      groupHeader({
        target: subscription.id,
        title: subscription.title || subscription.url,
        subtitle: subscription.url,
        count: members.length,
        collapsed: isCollapsed,
        subscription,
      }),
    );
    const notice = noticeBlock(subscription);
    if (notice) group.append(notice);

    if (members.length) {
      const list = serverList(members, running, connectedId, selectedId, pings, checks, showAddress);
      list.hidden = isCollapsed;
      group.append(list);
    } else if (!isCollapsed) {
      group.append(el("p", "muted empty", t("servers.emptyGroup")));
    }
    serversRoot.append(group);
  }

  if (standalone.length) {
    const isCollapsed = collapsed.has("__saved");
    const group = el("section", "group");
    group.dataset.collapsed = String(isCollapsed);
    group.append(
      groupHeader({
        target: "__saved",
        title: t("servers.savedGroup"),
        count: standalone.length,
        collapsed: isCollapsed,
      }),
    );
    const list = serverList(standalone, running, connectedId, selectedId, pings, checks, showAddress);
    list.hidden = isCollapsed;
    group.append(list);
    serversRoot.append(group);
  }
}
