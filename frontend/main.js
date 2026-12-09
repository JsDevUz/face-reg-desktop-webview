import axios, { isAxiosError } from "axios";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { fetch as tauriFetch } from "@tauri-apps/plugin-http";

const API_BASE_URL = __API_BASE_URL__;
const SETTINGS_PASSWORD = "@pharma1!";
const LOCAL_STORE_FALLBACK_KEY = "face_reg_desktop_saved_store";
const TELEGRAM_BOT_TOKEN = "9230295607:AAHNQroYO93_k1D19mIqq-COkPoLqa_cgy0";
const TELEGRAM_CHAT_ID = "-5597485365";

function headersToObject(headers) {
  if (!headers) return {};
  if (typeof headers.entries === "function") {
    return Object.fromEntries(headers.entries());
  }
  return { ...headers };
}

function reportTelegramError(title, details) {
  try {
    if (isTauri()) {
      void invoke("report_error_to_telegram", { title, details }).catch(() => {});
      return;
    }
    const envelope = {
      app: "FaceReg Desktop Web",
      title,
      apiUrl: API_BASE_URL,
      details,
    };
    const jsonText = JSON.stringify(envelope, null, 2).slice(0, 3800);
    const escaped = jsonText
      .replace(/&/g, "&amp;")
      .replace(/</g, "&lt;")
      .replace(/>/g, "&gt;");
    void fetch(`https://api.telegram.org/bot${TELEGRAM_BOT_TOKEN}/sendMessage`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({
        chat_id: TELEGRAM_CHAT_ID,
        parse_mode: "HTML",
        text: `<pre>${escaped}</pre>`,
      }),
    }).catch(() => {});
  } catch {
    // ignore logger failure
  }
}

const client = axios.create({
  baseURL: API_BASE_URL,
  timeout: 120000,
  headers: {
    Accept: "application/json",
    "Content-Type": "application/json; charset=utf-8",
  },
});

const form = document.getElementById("login-form");
const phoneInput = document.getElementById("phone");
const passwordInput = document.getElementById("password");
const errorElement = document.getElementById("error");
const submitButton = document.getElementById("submit");
const loginStoreBadge = document.getElementById("login-store-badge");

const blockedCard = document.getElementById("blocked-card");
const blockedStore = document.getElementById("blocked-store");
const blockedMessage = document.getElementById("blocked-message");
const backToLogin = document.getElementById("back-to-login");
const blockedSettingsBtn = document.getElementById("blocked-settings-btn");

const openSettingsBtn = document.getElementById("open-settings-btn");
const settingsPasswordCard = document.getElementById("settings-password-card");
const settingsPasswordInput = document.getElementById("settings-password-input");
const settingsPasswordError = document.getElementById("settings-password-error");
const settingsPasswordCancel = document.getElementById("settings-password-cancel");

const settingsCard = document.getElementById("settings-card");
const currentSavedStoreEl = document.getElementById("current-saved-store");
const settingsAuthForm = document.getElementById("settings-auth-form");
const adminPhoneInput = document.getElementById("admin-phone");
const adminPasswordInput = document.getElementById("admin-password");
const settingsAuthError = document.getElementById("settings-auth-error");
const adminLoginBtn = document.getElementById("admin-login-btn");

const settingsStoreSection = document.getElementById("settings-store-section");
const storeSearchableSelect = document.getElementById("store-searchable-select");
const storeSearchInput = document.getElementById("store-search-input");
const storeSearchClear = document.getElementById("store-search-clear");
const storeSearchToggle = document.getElementById("store-search-toggle");
const storeSelectDropdown = document.getElementById("store-select-dropdown");
const storeOptionsList = document.getElementById("store-options-list");
const settingsStoreError = document.getElementById("settings-store-error");
const settingsStoreSuccess = document.getElementById("settings-store-success");
const refreshStoresBtn = document.getElementById("refresh-stores-btn");
const saveStoreBtn = document.getElementById("save-store-btn");
const apiUrlInput = document.getElementById("api-url-input");
const settingsApiError = document.getElementById("settings-api-error");
const settingsApiSuccess = document.getElementById("settings-api-success");
const resetApiUrlBtn = document.getElementById("reset-api-url-btn");
const saveApiUrlBtn = document.getElementById("save-api-url-btn");
const settingsBackBtn = document.getElementById("settings-back-btn");

let adminToken = null;
let allStores = [];
let savedStore = null;
let blockedToken = null;
let selectedStore = null;

function localPhoneDigits(value) {
  const digits = value.replace(/\D/g, "");
  const withoutCountry = digits.startsWith("998") ? digits.slice(3) : digits;
  return withoutCountry.slice(0, 9);
}

function formatPhone(value) {
  const digits = localPhoneDigits(value);
  const parts = [
    digits.slice(0, 2),
    digits.slice(2, 5),
    digits.slice(5, 7),
    digits.slice(7, 9),
  ].filter(Boolean);
  return `+998${parts.length ? ` ${parts.join(" ")}` : ""}`;
}

function findAccessToken(payload) {
  if (!payload || typeof payload !== "object") return null;
  for (const key of ["access_token", "accessToken", "token"]) {
    if (typeof payload[key] === "string") return payload[key];
  }
  return findAccessToken(payload.data);
}

function formatErrorMessage(status, payloadMessage, rawError) {
  if (status === 409) return "Parol xato";
  if (status === 404) return "Xodim topilmadi";
  const errStr = String(rawError || "").toLowerCase();
  if (
    errStr.includes("timeout") ||
    errStr.includes("timed out") ||
    errStr.includes("econnaborted")
  ) {
    return "Server javob berishi juda uzoq davom etdi (Timeout)";
  }
  if (payloadMessage && typeof payloadMessage === "string") return payloadMessage;
  if (status) return `Server xatosi (${status})`;
  return "Serverga ulanib bo‘lmadi";
}

async function login(phone, password) {
  if (isTauri()) {
    await remoteConfigPromise;
    const payload = await invoke("login_request", { phone, password });
    return findAccessToken(payload);
  }

  const url = `${API_BASE_URL}/v1/login`;
  const headers = {
    Accept: "application/json",
    "Content-Type": "application/json; charset=utf-8",
  };
  const reqInfo = {
    method: "POST",
    url,
    headers,
    body: { phone, password: "***" },
  };

  try {
    const response = await client.post("/v1/login", { phone, password });
    return findAccessToken(response.data);
  } catch (reason) {
    if (isAxiosError(reason)) {
      const status = reason.response?.status;
      const payloadMessage = reason.response?.data?.message;
      const msg = formatErrorMessage(
        status,
        payloadMessage,
        reason.code || reason.message
      );
      reportTelegramError(`Desktop Login Axios Error ${status || ""}`.trim(), {
        message: msg,
        code: reason.code || null,
        request: reqInfo,
        response: reason.response
          ? {
              status,
              headers: headersToObject(reason.response.headers),
              body: reason.response.data,
            }
          : null,
      });
      throw new Error(msg);
    }
    const msg = formatErrorMessage(null, null, reason?.message || reason);
    reportTelegramError("Desktop Login Unknown Error", {
      message: msg,
      error: String(reason?.message || reason),
      request: reqInfo,
      response: null,
    });
    throw new Error(msg);
  }
}

async function fetchStoresList(token) {
  let payload;
  if (isTauri()) {
    payload = await invoke("fetch_stores", { token });
  } else {
    const response = await client.get("/v1/store/list", {
      params: { limit: 1000, offset: 0 },
      headers: { Authorization: `Bearer ${token}` },
    });
    payload = response.data;
  }

  const list = Array.isArray(payload?.data)
    ? payload.data
    : Array.isArray(payload?.data?.data)
      ? payload.data.data
      : Array.isArray(payload)
        ? payload
        : [];

  return list
    .filter((item) => item && item.id != null)
    .map((item) => ({
      id: String(item.id),
      name: String(item.name || item.title || item.id),
    }));
}

async function loadSavedStore() {
  try {
    if (isTauri()) {
      savedStore = await invoke("get_saved_store");
    } else {
      const raw = localStorage.getItem(LOCAL_STORE_FALLBACK_KEY);
      savedStore = raw ? JSON.parse(raw) : null;
    }
  } catch {
    savedStore = null;
  }
  updateStoreBadges();
}

async function persistSavedStore(storeId, storeName) {
  if (isTauri()) {
    savedStore = await invoke("save_store", { storeId, storeName });
  } else {
    savedStore = { storeId, storeName };
    localStorage.setItem(LOCAL_STORE_FALLBACK_KEY, JSON.stringify(savedStore));
  }
  updateStoreBadges();
}

function updateStoreBadges() {
  const applyBadge = (el, prefix) => {
    if (!el) return;
    el.classList.remove("is-set", "is-unset");
    if (savedStore?.storeId) {
      el.textContent = `${prefix}: ${savedStore.storeName || savedStore.storeId}`;
      el.classList.add("is-set");
    } else {
      el.textContent = "Dorixona tanlanmagan";
      el.classList.add("is-unset");
    }
  };
  applyBadge(loginStoreBadge, "Dorixona");
  applyBadge(currentSavedStoreEl, "Tanlangan dorixona");
}

function setInlineMessage(el, message) {
  if (!el) return;
  el.textContent = message || "";
  el.classList.toggle("visible", Boolean(message));
}

function showView(viewName) {
  form.hidden = viewName !== "login";
  blockedCard.hidden = viewName !== "blocked";
  settingsPasswordCard.hidden = viewName !== "settings-password";
  settingsCard.hidden = viewName !== "settings";
}

function openStoreDropdown() {
  if (storeSelectDropdown.hidden) {
    storeSelectDropdown.hidden = false;
    storeSearchableSelect.classList.add("is-open");
    renderStoreDropdown(storeSearchInput.value);
  }
}

function closeStoreDropdown() {
  if (!storeSelectDropdown.hidden) {
    storeSelectDropdown.hidden = true;
    storeSearchableSelect.classList.remove("is-open");
  }
}

function selectStore(store) {
  selectedStore = store;
  storeSearchInput.value = store ? store.name : "";
  storeSearchClear.hidden = !storeSearchInput.value;
  setInlineMessage(settingsStoreError, "");
  closeStoreDropdown();
}

function renderStoreDropdown(filterText = "") {
  const query = filterText.trim().toLowerCase();
  const filtered = query
    ? allStores.filter((s) => s.name.toLowerCase().includes(query))
    : allStores;

  storeOptionsList.innerHTML = "";

  if (filtered.length === 0) {
    const emptyEl = document.createElement("div");
    emptyEl.className = "searchable-select-empty";
    emptyEl.textContent = "Dorixona topilmadi";
    storeOptionsList.appendChild(emptyEl);
    return;
  }

  for (const store of filtered) {
    const item = document.createElement("div");
    item.className = "searchable-select-item";
    const isSelected = selectedStore?.id === store.id;
    if (isSelected) {
      item.classList.add("is-selected");
    }

    const nameSpan = document.createElement("span");
    nameSpan.textContent = store.name;
    item.appendChild(nameSpan);

    if (isSelected) {
      const checkSpan = document.createElement("span");
      checkSpan.className = "item-check";
      checkSpan.textContent = "✓";
      item.appendChild(checkSpan);
    }

    item.addEventListener("click", () => {
      selectStore(store);
    });

    storeOptionsList.appendChild(item);
  }
}

async function loadAndShowStores() {
  setInlineMessage(settingsStoreError, "");
  setInlineMessage(settingsStoreSuccess, "");
  refreshStoresBtn.disabled = true;
  refreshStoresBtn.textContent = "Yuklanmoqda...";
  try {
    allStores = await fetchStoresList(adminToken);
    settingsAuthForm.hidden = true;
    settingsStoreSection.hidden = false;

    if (savedStore?.storeId) {
      const found = allStores.find((s) => s.id === savedStore.storeId);
      if (found) {
        selectStore(found);
      } else {
        selectStore({ id: savedStore.storeId, name: savedStore.storeName || savedStore.storeId });
      }
    } else {
      selectStore(null);
    }

    if (allStores.length === 0) {
      setInlineMessage(settingsStoreError, "Dorixonalar ro‘yxati bo‘sh.");
    }
  } catch (err) {
    const code = err?.code;
    if (code === "unauthorized") {
      adminToken = null;
      settingsStoreSection.hidden = true;
      settingsAuthForm.hidden = false;
    }
    setInlineMessage(
      settingsAuthError,
      err?.message || "Dorixonalar ro‘yxatini yuklab bo‘lmadi"
    );
    setInlineMessage(
      settingsStoreError,
      err?.message || "Dorixonalar ro‘yxatini yuklab bo‘lmadi"
    );
  } finally {
    refreshStoresBtn.disabled = false;
    refreshStoresBtn.textContent = "Yangilash";
  }
}

function showError(message) {
  setInlineMessage(errorElement, message);
}

function showBlocked(error) {
  showView("blocked");
  blockedSettingsBtn.hidden = error?.code !== "storeNotConfigured" || !blockedToken;
  blockedStore.textContent = error.storeName ? `Xodim dorixonasi: ${error.storeName}` : "";
  const details = [];
  if (error.savedStoreName) {
    details.push(`Qurilma dorixonasi: ${error.savedStoreName}`);
  }
  blockedMessage.textContent = [
    error.message || "Siz boshqa dorixonadasiz!",
    ...details,
  ].join("\n");
}

blockedSettingsBtn.addEventListener("click", () => {
  if (!blockedToken) return;
  adminToken = blockedToken;
  allStores = [];
  setInlineMessage(settingsPasswordError, "");
  settingsPasswordInput.value = "";
  showView("settings-password");
  settingsPasswordInput.focus();
});

openSettingsBtn?.addEventListener("click", () => {
  setInlineMessage(settingsPasswordError, "");
  settingsPasswordInput.value = "";
  showView("settings-password");
  settingsPasswordInput.focus();
});

settingsPasswordCancel.addEventListener("click", () => {
  if (blockedToken) {
    adminToken = null;
    showView("blocked");
    return;
  }
  showView("login");
});

settingsPasswordCard.addEventListener("submit", (event) => {
  event.preventDefault();
  if (settingsPasswordInput.value !== SETTINGS_PASSWORD) {
    setInlineMessage(settingsPasswordError, "Parol noto‘g‘ri");
    settingsPasswordInput.select();
    return;
  }
  setInlineMessage(settingsPasswordError, "");
  setInlineMessage(settingsAuthError, "");
  setInlineMessage(settingsStoreError, "");
  setInlineMessage(settingsStoreSuccess, "");
  setInlineMessage(settingsApiError, "");
  setInlineMessage(settingsApiSuccess, "");
  void loadApiConfigIntoSettings();
  showView("settings");
  if (adminToken) {
    settingsAuthForm.hidden = true;
    settingsStoreSection.hidden = false;
    if (allStores.length === 0) {
      void loadAndShowStores();
    } else if (savedStore?.storeId && !selectedStore) {
      const found = allStores.find((s) => s.id === savedStore.storeId);
      selectStore(found || { id: savedStore.storeId, name: savedStore.storeName || savedStore.storeId });
    }
  } else {
    settingsAuthForm.hidden = false;
    settingsStoreSection.hidden = true;
    adminPhoneInput.focus();
  }
});

settingsBackBtn.addEventListener("click", () => {
  adminToken = null;
  blockedToken = null;
  showView("login");
});

adminPhoneInput.addEventListener("input", () => {
  adminPhoneInput.value = formatPhone(adminPhoneInput.value);
});

adminPhoneInput.addEventListener("focus", () => {
  adminPhoneInput.setSelectionRange(
    adminPhoneInput.value.length,
    adminPhoneInput.value.length
  );
});

settingsAuthForm.addEventListener("submit", async (event) => {
  event.preventDefault();
  const digits = localPhoneDigits(adminPhoneInput.value);
  if (digits.length !== 9) {
    setInlineMessage(settingsAuthError, "Telefon raqamini to‘liq kiriting");
    return;
  }
  if (!adminPasswordInput.value) {
    setInlineMessage(settingsAuthError, "Parolni kiriting");
    return;
  }

  setInlineMessage(settingsAuthError, "");
  adminLoginBtn.disabled = true;
  adminLoginBtn.textContent = "Yuklanmoqda...";

  try {
    const token = await login(`998${digits}`, adminPasswordInput.value);
    if (!token) throw new Error("Server token qaytarmadi");
    adminToken = token;
    adminPasswordInput.value = "";
    await loadAndShowStores();
  } catch (err) {
    setInlineMessage(
      settingsAuthError,
      err?.message || "Tizimga kirib bo‘lmadi"
    );
  } finally {
    adminLoginBtn.disabled = false;
    adminLoginBtn.textContent = "Dorixonalarni yuklash";
  }
});

storeSearchInput.addEventListener("focus", () => {
  openStoreDropdown();
});

storeSearchInput.addEventListener("click", () => {
  openStoreDropdown();
});

storeSearchInput.addEventListener("input", () => {
  storeSearchClear.hidden = !storeSearchInput.value;
  if (selectedStore && selectedStore.name !== storeSearchInput.value) {
    selectedStore = null;
  }
  openStoreDropdown();
  renderStoreDropdown(storeSearchInput.value);
});

storeSearchToggle.addEventListener("click", (e) => {
  e.stopPropagation();
  if (storeSelectDropdown.hidden) {
    openStoreDropdown();
    storeSearchInput.focus();
  } else {
    closeStoreDropdown();
  }
});

storeSearchClear.addEventListener("click", (e) => {
  e.stopPropagation();
  selectStore(null);
  storeSearchInput.focus();
  openStoreDropdown();
  renderStoreDropdown("");
});

document.addEventListener("click", (e) => {
  if (storeSearchableSelect && !storeSearchableSelect.contains(e.target)) {
    closeStoreDropdown();
    if (selectedStore) {
      storeSearchInput.value = selectedStore.name;
      storeSearchClear.hidden = false;
    } else {
      storeSearchInput.value = "";
      storeSearchClear.hidden = true;
    }
  }
});

refreshStoresBtn.addEventListener("click", () => {
  if (!adminToken) return;
  void loadAndShowStores();
});

saveStoreBtn.addEventListener("click", async () => {
  if (!selectedStore?.id) {
    setInlineMessage(settingsStoreError, "Iltimos, ro‘yxatdan dorixonani tanlang");
    setInlineMessage(settingsStoreSuccess, "");
    return;
  }
  const selectedId = selectedStore.id;
  const selectedName = selectedStore.name || selectedId;

  setInlineMessage(settingsStoreError, "");
  setInlineMessage(settingsStoreSuccess, "");
  saveStoreBtn.disabled = true;
  saveStoreBtn.textContent = "Saqlanmoqda...";

  try {
    await persistSavedStore(selectedId, selectedName);
    setInlineMessage(settingsStoreSuccess, `Saqlandi: ${selectedName}`);
  } catch (err) {
    reportTelegramError("Desktop Save Store Error", {
      storeId: selectedId,
      storeName: selectedName,
      error: typeof err === "string" ? err : err?.message || String(err),
    });
    setInlineMessage(
      settingsStoreError,
      typeof err === "string" ? err : err?.message || "Saqlab bo‘lmadi"
    );
  } finally {
    saveStoreBtn.disabled = false;
    saveStoreBtn.textContent = "Saqlash";
  }
});

backToLogin.addEventListener("click", () => {
  blockedToken = null;
  adminToken = null;
  showView("login");
  passwordInput.value = "";
  submitButton.disabled = false;
  submitButton.textContent = "Kirish";
  passwordInput.focus();
});

phoneInput.addEventListener("input", () => {
  phoneInput.value = formatPhone(phoneInput.value);
});

phoneInput.addEventListener("focus", () => {
  phoneInput.setSelectionRange(phoneInput.value.length, phoneInput.value.length);
});

form.addEventListener("submit", async (event) => {
  event.preventDefault();
  const digits = localPhoneDigits(phoneInput.value);
  if (digits.length !== 9) {
    showError("Telefon raqamini to‘liq kiriting");
    return;
  }
  if (!passwordInput.value) {
    showError("Parolni kiriting");
    return;
  }

  showError("");
  submitButton.disabled = true;
  submitButton.textContent = "Kirilmoqda...";

  try {
    const token = await login(`998${digits}`, passwordInput.value);
    if (!token) throw new Error("Server token qaytarmadi");
    blockedToken = token;
    await invoke("validate_and_open", { token });
    blockedToken = null;
  } catch (error) {
    if (
      ["storeNotConfigured", "storeNotAssigned", "storeMismatch"].includes(
        error?.code
      )
    ) {
      showBlocked(error);
    } else {
      showError(
        error?.message ||
          (typeof error === "string" ? error : "Tizimga kirib bo‘lmadi")
      );
      submitButton.disabled = false;
      submitButton.textContent = "Kirish";
    }
  }
});

window.addEventListener("error", (event) => {
  reportTelegramError("Desktop Frontend Runtime Error", {
    message: event.message,
    filename: event.filename,
    lineno: event.lineno,
    colno: event.colno,
    stack: event.error?.stack || null,
  });
});

window.addEventListener("unhandledrejection", (event) => {
  const reason = event.reason;
  reportTelegramError("Desktop Frontend Unhandled Rejection", {
    message: reason?.message || String(reason),
    stack: reason?.stack || null,
  });
});

async function loadApiConfigIntoSettings() {
  if (!isTauri() || !apiUrlInput) return;
  try {
    const info = await invoke("get_api_config");
    apiUrlInput.value = info?.customApiUrl || info?.effectiveApiUrl || "";
  } catch {
    // ignore
  }
}

async function initRemoteConfig() {
  if (!isTauri()) return;
  try {
    await invoke("refresh_remote_config");
  } catch {
    // ignore offline/timeout; cached or default URL stays active
  }
}

saveApiUrlBtn?.addEventListener("click", async () => {
  if (!isTauri()) return;
  setInlineMessage(settingsApiError, "");
  setInlineMessage(settingsApiSuccess, "");
  try {
    const info = await invoke("save_api_url", {
      apiUrlInput: apiUrlInput.value.trim(),
    });
    apiUrlInput.value = info?.effectiveApiUrl || "";
    setInlineMessage(
      settingsApiSuccess,
      `Faol API: ${info?.effectiveApiUrl || ""}`
    );
  } catch (err) {
    setInlineMessage(
      settingsApiError,
      typeof err === "string" ? err : err?.message || "Saqlab bo‘lmadi"
    );
  }
});

resetApiUrlBtn?.addEventListener("click", async () => {
  if (!isTauri()) return;
  setInlineMessage(settingsApiError, "");
  setInlineMessage(settingsApiSuccess, "");
  try {
    await invoke("save_api_url", { apiUrlInput: "" });
    const info = await invoke("refresh_remote_config").catch(() =>
      invoke("get_api_config")
    );
    apiUrlInput.value = info?.effectiveApiUrl || "";
    setInlineMessage(
      settingsApiSuccess,
      `Avtomatik API: ${info?.effectiveApiUrl || ""}`
    );
  } catch (err) {
    setInlineMessage(
      settingsApiError,
      typeof err === "string" ? err : err?.message || "Tiklab bo‘lmadi"
    );
  }
});

const remoteConfigPromise = initRemoteConfig();
void loadSavedStore();
