// SPDX-License-Identifier: AGPL-3.0-or-later
// Language switching and download links from the latest GitHub release.
(function () {
  const TEXT = window.SITE_TEXT;
  const STORAGE_KEY = "ga300lab.site.lang";
  let lang = "en";
  let release = null;

  const format = (template, params) => template.replace(/\{(\w+)\}/g, (m, k) => (k in params ? params[k] : m));
  const t = (key, params = {}) => format((TEXT[lang] && TEXT[lang][key]) || TEXT.en[key] || key, params);

  function initialLanguage() {
    try {
      const saved = localStorage.getItem(STORAGE_KEY);
      if (saved && TEXT[saved]) return saved;
    } catch {}
    const preferred = (navigator.languages || [navigator.language || "en"]).map((l) => l.slice(0, 2).toLowerCase());
    return preferred.find((l) => TEXT[l]) || "en";
  }

  function renderRelease() {
    const info = document.getElementById("release-info");
    if (!release) {
      info.textContent = release === false ? t("releaseFallback") : t("releaseInfo");
      return;
    }
    const date = new Date(release.published_at).toLocaleDateString(lang);
    const tag = release.tag_name;
    info.textContent = t("releaseLatest", { tag, date });
    const badge = document.getElementById("version-badge");
    badge.textContent = t("versionBadge", { version: tag.replace(/^v/, ""), date });
    badge.hidden = false;
    document.getElementById("download-button").textContent = t("downloadVersion", { tag });
    document.getElementById("footer-version").textContent = ` · ${tag}`;
    // The Android card says whether the APK is signed or a debug build.
    const android = document.querySelector('.download[data-platform="android"] .download-link span');
    if (android && android.dataset.debug === "true") android.textContent = t("androidDebug");
  }

  function apply(next) {
    lang = next;
    document.documentElement.lang = lang;
    document.title = t("title");
    document.querySelectorAll("[data-i18n]").forEach((el) => (el.textContent = t(el.dataset.i18n)));
    document.querySelectorAll("[data-i18n-html]").forEach((el) => (el.innerHTML = t(el.dataset.i18nHtml)));
    document.querySelectorAll("img[data-shot]").forEach((img) => {
      img.src = `assets/screenshots/${lang}/${img.dataset.shot}.jpg`;
      img.alt = img.closest("figure").querySelector("figcaption").textContent;
    });
    document.querySelectorAll(".lang-switch button").forEach((b) => b.setAttribute("aria-pressed", String(b.dataset.lang === lang)));
    renderRelease();
  }

  document.querySelectorAll(".lang-switch button").forEach((button) =>
    button.addEventListener("click", () => {
      try {
        localStorage.setItem(STORAGE_KEY, button.dataset.lang);
      } catch {}
      apply(button.dataset.lang);
    }),
  );
  apply(initialLanguage());

  // [platform, file patterns, label of each file in the small list]
  const platforms = {
    android: [[/android-universal\.apk$/i, "APK"], [/android-universal-debug\.apk$/i, "debug APK"]],
    windows: [[/-setup\.exe$/i, ".exe"], [/\.msi$/i, ".msi"]],
    macos: [[/_aarch64\.dmg$/i, "Apple Silicon"], [/_x64\.dmg$/i, "Intel"]],
    linux: [[/\.AppImage$/i, "AppImage"], [/\.deb$/i, ".deb"], [/\.rpm$/i, ".rpm"]],
    ios: [[/\.ipa$/i, "IPA"]],
    cli: [
      [/x86_64-unknown-linux-gnu\.tar\.gz$/i, "Linux x64"],
      [/aarch64-unknown-linux-gnu\.tar\.gz$/i, "Linux ARM64"],
      [/aarch64-apple-darwin\.tar\.gz$/i, "macOS Apple Silicon"],
      [/x86_64-apple-darwin\.tar\.gz$/i, "macOS Intel"],
      [/x86_64-pc-windows-msvc\.zip$/i, "Windows"],
    ],
  };

  fetch("https://api.github.com/repos/napo/ga300lab/releases/latest")
    .then((response) => {
      if (!response.ok) throw new Error(`HTTP ${response.status}`);
      return response.json();
    })
    .then((data) => {
      release = data;
      for (const [platform, rules] of Object.entries(platforms)) {
        const card = document.querySelector(`.download[data-platform="${platform}"]`);
        const found = rules.flatMap(([pattern, label]) =>
          data.assets.filter((a) => pattern.test(a.name)).map((asset) => ({ asset, label })),
        );
        if (!card) continue;
        if (found.length === 0) {
          // Not in this release (e.g. the optional iOS build): leave the card out.
          if (platform === "ios") card.hidden = true;
          continue;
        }
        card.querySelector(".download-link").href = found[0].asset.browser_download_url;
        if (platform === "android" && /-debug\.apk$/i.test(found[0].asset.name)) {
          card.querySelector(".download-link span").dataset.debug = "true";
        }
        if (found.length > 1) {
          const files = document.createElement("span");
          files.className = "files";
          for (const { asset, label } of found) {
            const link = document.createElement("a");
            link.href = asset.browser_download_url;
            link.textContent = label;
            link.title = asset.name;
            files.appendChild(link);
          }
          card.appendChild(files);
        }
      }
      renderRelease();
    })
    .catch(() => {
      release = false;
      renderRelease();
    });
})();
