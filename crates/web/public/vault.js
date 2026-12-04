// Mã hóa đầu-cuối. Khóa dữ liệu (AES-GCM 256) sinh trên máy; lên server chỉ có bản đã bọc bằng
// khóa lấy từ passkey (WebAuthn PRF, mở bằng Face ID / vân tay). Server không đọc được dữ liệu.
// Trên máy: khóa giữ dạng CryptoKey không xuất được trong IndexedDB riêng, khỏi hỏi Face ID mỗi lần mở app.
(() => {
  const enc = new TextEncoder();
  const dec = new TextDecoder();
  const SALT = enc.encode('capy-vi/data-key/v1'); // đầu vào PRF, cố định
  const rand = (n) => crypto.getRandomValues(new Uint8Array(n));

  const b64 = (bytes) => {
    let s = '';
    for (let i = 0; i < bytes.length; i += 0x8000) s += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
    return btoa(s);
  };
  const unb64 = (s) => Uint8Array.from(atob(s), (c) => c.charCodeAt(0));

  // Kho khóa: một database nhỏ, tách khỏi dữ liệu app.
  const store = (mode, run) =>
    new Promise((resolve, reject) => {
      const open = indexedDB.open('capy-vault', 1);
      open.onupgradeneeded = () => open.result.createObjectStore('k');
      open.onerror = () => reject(open.error);
      open.onsuccess = () => {
        const db = open.result;
        const tx = db.transaction('k', mode);
        const req = run(tx.objectStore('k'));
        tx.oncomplete = () => { db.close(); resolve(req.result); };
        tx.onerror = () => { db.close(); reject(tx.error); };
      };
    });
  const load = (name) => store('readonly', (s) => s.get(name));
  const save = (name, value) => store('readwrite', (s) => s.put(value, name));

  let key = null;
  // Khóa mới tạo, chỉ giữ trong bộ nhớ cho tới khi server đã lưu bản bọc (commit). Lưu lên server lỗi
  // thì bỏ: chưa có gì được mã hóa bằng nó, lần bấm sau tạo lại từ passkey đang chờ.
  let staged = null;
  // Passkey đã tạo nhưng chưa lấy được khóa (đọc sẵn: lúc bấm không được chờ gì trước Face ID).
  let pending = null;
  load('pending').then((v) => { pending = v ?? null; }).catch(() => {});
  const dataKey = async () => (key ??= (await load('data')) ?? null);

  // Khóa bọc (AES-KW) dẫn xuất từ đầu ra PRF của passkey.
  const kek = async (prf) => {
    const base = await crypto.subtle.importKey('raw', prf, 'HKDF', false, ['deriveKey']);
    return crypto.subtle.deriveKey(
      { name: 'HKDF', hash: 'SHA-256', salt: new Uint8Array(32), info: SALT },
      base, { name: 'AES-KW', length: 256 }, false, ['wrapKey', 'unwrapKey'],
    );
  };

  const prfOf = (cred) => cred.getClientExtensionResults().prf?.results?.first;

  const assert = async (ids) => {
    const cred = await navigator.credentials.get({
      publicKey: {
        challenge: rand(32), // chỉ dùng để lấy khóa, không xác thực với server
        rpId: location.hostname,
        allowCredentials: ids.map((id) => ({ type: 'public-key', id: unb64(id) })),
        userVerification: 'required',
        extensions: { prf: { eval: { first: SALT } } },
      },
    });
    const prf = prfOf(cred);
    if (!prf) throw new Error('unsupported');
    return { id: b64(new Uint8Array(cred.rawId)), prf };
  };

  const keep = async (k) => {
    await save('data', k);
    key = k;
  };

  // Passkey mới cho người chưa có khóa: sinh khóa dữ liệu, bọc, trả slot để lưu lên server.
  // Chưa lưu khóa trên máy: đợi `commit()` sau khi server nhận slot.
  const fresh = async (credential, prf) => {
    const data = await crypto.subtle.generateKey({ name: 'AES-GCM', length: 256 }, true, ['encrypt', 'decrypt']);
    const wrapped = new Uint8Array(await crypto.subtle.wrapKey('raw', data, await kek(prf), 'AES-KW'));
    // Bản giữ trên máy không xuất được.
    const local = await crypto.subtle.importKey('raw', await crypto.subtle.exportKey('raw', data), 'AES-GCM', false, ['encrypt', 'decrypt']);
    const slot = JSON.stringify({ credential, wrapped: b64(wrapped) });
    staged = { key: local, slot };
    return slot;
  };

  window.capyVault = {
    ready: async () => !!(await dataKey()),

    // Server đã lưu đúng slot này: giờ mới giữ khóa tương ứng trên máy và bỏ passkey đang chờ.
    commit: async (slot) => {
      if (staged?.slot !== slot) throw new Error('Khóa đã đổi, hãy mở khóa lại');
      await keep(staged.key);
      staged = null;
      pending = null;
      await save('pending', null);
    },

    // Server không nhận slot: bỏ khóa mới (chưa mã hóa gì bằng nó). Passkey đang chờ giữ lại để thử lại;
    // nếu là 409 (máy khác đã tạo khóa) thì lần sau đi nhánh mở khóa có sẵn, passkey này không còn dùng.
    discard: async () => {
      staged = null;
    },

    // slots: JSON `{user, slots:[{credential, wrapped}]}` từ GET /api/keys.
    // Trả JSON slot mới cần POST /api/keys (lần đầu), hoặc null khi chỉ mở khóa.
    unlock: async (keysJson) => {
      const { user, slots } = JSON.parse(keysJson);
      if (slots.length) {
        const { id, prf } = await assert(slots.map((s) => s.credential));
        const slot = slots.find((s) => s.credential === id);
        const k = await crypto.subtle.unwrapKey(
          'raw', unb64(slot.wrapped), await kek(prf), 'AES-KW', 'AES-GCM', false, ['encrypt', 'decrypt'],
        );
        await keep(k);
        return null;
      }
      // Lần đầu: tạo passkey (gọi ngay, không await gì trước để giữ cử chỉ người dùng trên iOS).
      // Có máy chỉ trả PRF khi đăng nhập → hỏi Face ID lần hai;
      // nếu iOS chặn (mất cử chỉ người dùng) thì lần bấm sau dùng lại passkey đang chờ.
      if (!pending) {
        const cred = await navigator.credentials.create({
          publicKey: {
            challenge: rand(32),
            rp: { id: location.hostname, name: 'Capy Ví' },
            user: { id: rand(16), name: user, displayName: user },
            pubKeyCredParams: [{ type: 'public-key', alg: -7 }, { type: 'public-key', alg: -257 }],
            authenticatorSelection: { residentKey: 'required', userVerification: 'required' },
            extensions: { prf: { eval: { first: SALT } } },
          },
        });
        const ext = cred.getClientExtensionResults().prf;
        if (ext && ext.enabled === false) throw new Error('unsupported');
        pending = b64(new Uint8Array(cred.rawId));
        // Giữ id passkey tới khi server nhận khóa: lưu lỗi thì lần bấm sau dùng lại, không tạo passkey mới.
        await save('pending', pending);
        const prf = prfOf(cred);
        if (prf) return fresh(pending, prf);
      }
      const { prf } = await assert([pending]);
      return fresh(pending, prf);
    },

    // Mã hóa chuỗi (JSON khoản chi), gắn với id qua AAD (r:/p: tách khoản chi và ảnh) để server không tráo bản mã.
    seal: async (text, id) => {
      const aad = 'r:' + id;
      const iv = rand(12);
      const ct = new Uint8Array(
        await crypto.subtle.encrypt({ name: 'AES-GCM', iv, additionalData: enc.encode(aad) }, await dataKey(), enc.encode(text)),
      );
      const out = new Uint8Array(12 + ct.length);
      out.set(iv);
      out.set(ct, 12);
      return b64(out);
    },

    open: async (data, id) => {
      const aad = 'r:' + id;
      const bytes = unb64(data);
      const pt = await crypto.subtle.decrypt(
        { name: 'AES-GCM', iv: bytes.subarray(0, 12), additionalData: enc.encode(aad) }, await dataKey(), bytes.subarray(12),
      );
      return dec.decode(pt);
    },

    sealBlob: async (blob, id) => {
      const aad = 'p:' + id;
      const iv = rand(12);
      const ct = await crypto.subtle.encrypt(
        { name: 'AES-GCM', iv, additionalData: enc.encode(aad) }, await dataKey(), await blob.arrayBuffer(),
      );
      return new Blob([iv, ct], { type: 'application/octet-stream' });
    },

    openBlob: async (blob, id) => {
      const aad = 'p:' + id;
      const bytes = new Uint8Array(await blob.arrayBuffer());
      const pt = await crypto.subtle.decrypt(
        { name: 'AES-GCM', iv: bytes.subarray(0, 12), additionalData: enc.encode(aad) }, await dataKey(), bytes.subarray(12),
      );
      return new Blob([pt], { type: 'image/jpeg' });
    },
  };
})();
