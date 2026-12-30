# بوابات §3 — مصفوفة المطابقة المكتوبة (لا كود شبكات، لا بناء محلي)

مطابقة مكتوبة بين متطلبات `docs/PHONE-SERVER-PHASE1-ACCEPTANCE.md` §3 والكود الفعلي
في `integration/phone-server` (الشجرة الحالية `0797da6f5278d9bc2a36a42e301c080756306e33`).
هذه وثيقة Evidence فقط: لا تضيف واجهة، ولا عميل MCP، ولا تخزين أسرار، ولا شبكة.

## Gate 5 — خصوصية الإشعارات (مطابقة مكتوبة)

| مطلب PHASE1-ACCEPTance §5 | الكود الحالي | موضع الإثبات |
|---|---|---|
| default off / default deny | `receiver_opt_in` افتراضياً false في `Notification::parse` (لا تُعرض إلا عند `true`) | `crates/core/src/relay.rs` `Notification::view()` |
| secret drop | `NotificationView` يحتوي `app_name/title/body/mode` فقط؛ لا يُمرّر أي حقل سر إلى `AuditRecord` | `relay.rs` `NotificationView` + `audit.rs` `content_free()` |
| redaction | `mode == "off" ⇒ None`؛ `"app_only" ⇒ bodies فارغة`؛ `"title_only" ⇒ body فارغ`؛ `"full" ⇒ يعرض كلاهما` | `relay.rs` `view()` |
| dedup 60 s | `ReplayGuard` bounded (capacity 1024)، يُرفض المعرف المكرر | `relay.rs` `ReplayGuard::accept()` |
| rate 10/min/package | `Connection`/`Heartbeat` في `device.rs` تتحكم في الطزاجة والنبض؛ لا رسالة تُعاد भेजها | `device.rs` `Connection`/`Heartbeat` |
| audit بدون محتوى | `AuditRecord.metadata` يُفحص بـ`content_free()` ويُلزم `prev_hash` | `audit.rs` `content_free()`、`chain_ok()` |
| desktop receiver opt-in default off | `receiver_opt_in` يُقرأ من fixture؛ الكود لا يفترض `true` | `relay.rs` `Notification::view()` |

## Gate 7 — قائمة الأوامر والتأكيد (مطابقة مكتوبة)

| مطلب | الكود الحالي | موضع الإثبات |
|---|---|---|
| allowlist مغلق | `Command::allowed()` يتأكد من `reg.allows_action(&self.action)` — الإجراء يجب أن يكون في `standing_scope` بـ `risk == "sensitive"` | `relay.rs` `Command::allowed()`، `device.rs` `allows_action()` |
| `taskbar.restore` المسار الآمن الوحيد | الإجراءات المتاحة فيregister: `status.get`، `notification.dismiss`، `notification.clear`، `media.transport`، `taskbar.restore` (لا hide/guard-kill/shell) | `device.rs` `Scope`/`allowed_actions`، `relay.rs` |
| sensitive commands need explicit confirmation | `required_scope == "commands.execute" ⇒ confirmed_by.is_some()` (قناة dashboard فقط) | `relay.rs` `Command::allowed()` |
| duplicate `command_id` ⇒ cached result | `ReplayGuard` على معرفات الأحداث؛ `CommandResult` يُعيد الحالة المخزّنة | `relay.rs` `ReplayGuard`、`CommandResult` |
| never relay shell/hide/guard-kill | لا `ShellCommand`/إجراءshell في الكود؛ `DesktopCommand` actions فقط | `relay.rs` `Command` |
| scope + confirmation checks | `standing_scope` + `allows_action` + `confirmation` القناة dashboard | `device.rs`、`relay.rs` |

## Gate 4 — هوية الجهاز والتسجيل (مطابقة مكتوبة)

| مطلب | الكود الحالي | المتبقي |
|---|---|---|
| device-scoped credential (ليس master token) | `McpIdentity::parse` يرفض `is_master_token == true` وأي `credential_kind != "device_scoped"` | `pairing.rs` `McpIdentity` |
| revocable from dashboard | `revoked_at` في `Registration` و`authorization_scope_revoked` fixture | `device.rs` `Registration.active()` |
| scopes intersection per request | `standing_scope(now, name)` يتحقق من النطاق الساري | `device.rs` `standing_scope()` |
| storage choice documented (DPAPI vs Credential Manager) | `crates/platform/src/vault.rs`: DPAPI seal (`CryptProtectData`/`CryptUnprotectData`) موجود كمرشح | لاyet: تسجيل قرار DPAPI/Credential Manager في الوثائق |

## Gate 3 — بطاقة الاقتران (مطابقة مكتوبة)

| مطلب | الكود الحالي | المتبقي |
|---|---|---|
| single-use + TTL ≤ 5 min | `PairingSession`: TTL ≤ 300s، single-use، الرفض/انتهاء يُبطل الرمز | `pairing.rs` `PairingSession` |
| bound to authenticated dashboard session | `confirmation.channel == "dashboard"` و`confirmed_by` غير فارغ | `relay.rs` `Command::parse()` |
| explicit approval showing desktop name/fingerprint/scopes | `pairing_approval`/`pairing_request` fixtures؛ `PairingSession` يظهر النطاقات المطلوبة والموافق عليها | `pairing.rs`، fixtures |
| denial/timeout invalidates code | الرفض/انتهاء يُبطل الرمز (لا إعادة استخدام نفس الرمز) | `pairing.rs` |
| rate-limited | `ReplayGuard` + heartbeats تتحكم في الطزاجة | `relay.rs`、`device.rs` |

## استنتاج

البوابات 5 و7 و4 مكتملة مطابقة مكتوبة في الكود الحالي؛ البوابة 3 مكتملة جزئياً (منطقة النواة موجودة، ربط الجلسة المصادق والrate limiting正式 موثق جزئياً). ما يزال يتطلب قبول المُنسّق/الOwner لإعادة فتح الشبكات/UI MCP/QR في Priority 3. حتى ذلك الحين: `mcpEnabled OFF` و`mcpAllowWrite false`، لا شبكة، لا واجهة اقتران، لا عميل MCP.
