// Passkey: đăng nhập (server kiểm chữ ký) và mã hóa đầu-cuối trong cùng một lần Face ID / vân tay.
// Khóa dữ liệu (AES-GCM 256) sinh trên máy; lên server chỉ có bản đã bọc bằng khóa lấy từ passkey
// (WebAuthn PRF). Server không đọc được dữ liệu.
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
  const b64u = (buf) => b64(new Uint8Array(buf)).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');
  const unb64u = (s) => unb64(s.replace(/-/g, '+').replace(/_/g, '/') + '='.repeat((4 - (s.length % 4)) % 4));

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
  // Passkey vừa dùng để đăng ký / đăng nhập và đầu ra PRF của nó (chỉ trong bộ nhớ).
  let last = null;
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
      if (staged?.slot !== slot) throw new Error('Khóa đã đổi, hãy đăng nhập lại');
      await keep(staged.key);
      staged = null;
    },

    // Đăng ký thất bại (tên trùng, hết lượt, mất mạng): passkey vừa tạo thành rác trong ứng dụng Mật khẩu.
    // Báo cho trình quản lý mật khẩu xóa nó (Safari 26, Chrome 132+; máy cũ bỏ qua).
    forget: async () => {
      if (last?.via !== 'create') return;
      await PublicKeyCredential.signalUnknownCredential?.({ rpId: location.hostname, credentialId: last.id }).catch(() => {});
      last = null;
    },

    // Server không nhận slot: bỏ khóa mới (chưa mã hóa gì bằng nó).
    discard: async () => {
      staged = null;
    },

    // Đăng xuất: bỏ khóa dữ liệu khỏi máy này.
    wipe: async () => {
      key = staged = last = null;
      await store('readwrite', (s) => s.clear());
    },

    // Tạo tài khoản: passkey mới (Face ID / vân tay). Trả JSON gửi POST /api/auth/register.
    // Gọi ngay trong cử chỉ bấm, không await gì trước (Safari iOS).
    signUp: async (challenge, name) => {
      const cred = await navigator.credentials.create({
        publicKey: {
          challenge: unb64u(challenge),
          rp: { id: location.hostname, name: 'Capy Ví' },
          user: { id: rand(16), name, displayName: name }, // tên hiện trong ứng dụng Mật khẩu / bảng Face ID
          pubKeyCredParams: [{ type: 'public-key', alg: -7 }], // ES256: iCloud Keychain, Google Password Manager
          authenticatorSelection: { residentKey: 'required', userVerification: 'required' },
          attestation: 'none',
          extensions: { prf: { eval: { first: SALT } } },
        },
      });
      last = { id: b64u(cred.rawId), prf: prfOf(cred) ?? null, via: 'create' };
      // iPhone thường chưa trả khóa PRF lúc tạo passkey: xin ngay một lần Face ID nữa với đúng passkey vừa
      // tạo, ngay trong bước đăng ký (người dùng không phải "mở khóa" riêng). Máy không cho (vd. hết cử chỉ
      // bấm) thì thôi: app nhắc bấm Đăng nhập để hoàn tất.
      if (!last.prf) {
        try {
          const a = await navigator.credentials.get({
            publicKey: {
              challenge: rand(32), // chỉ để lấy PRF, không gửi server
              rpId: location.hostname,
              allowCredentials: [{ type: 'public-key', id: cred.rawId }],
              userVerification: 'required',
              extensions: { prf: { eval: { first: SALT } } },
            },
          });
          last.prf = prfOf(a) ?? null;
        } catch {}
      }
      return JSON.stringify({
        name,
        id: last.id,
        client_data: b64u(cred.response.clientDataJSON),
        attestation: b64u(cred.response.attestationObject),
      });
    },

    // Đăng nhập: chọn passkey đã có trên máy / đồng bộ (iCloud, Google). Trả JSON gửi POST /api/auth/login.
    signIn: async (challenge, name) => {
      const cred = await navigator.credentials.get({
        publicKey: {
          challenge: unb64u(challenge),
          rpId: location.hostname,
          userVerification: 'required',
          extensions: { prf: { eval: { first: SALT } } },
        },
      });
      last = { id: b64u(cred.rawId), prf: prfOf(cred) ?? null, via: 'get' };
      return JSON.stringify({
        name: name || null,
        id: last.id,
        client_data: b64u(cred.response.clientDataJSON),
        authenticator_data: b64u(cred.response.authenticatorData),
        signature: b64u(cred.response.signature),
      });
    },

    // Sau đăng ký / đăng nhập: mở khóa dữ liệu bằng PRF của passkey vừa dùng.
    // keysJson = GET /api/keys. Trả JSON slot mới cần POST /api/keys (tài khoản chưa có khóa), hoặc null.
    unlock: async (keysJson) => {
      const { slots } = JSON.parse(keysJson);
      if (!last?.prf) throw new Error(last?.via === 'get' ? 'unsupported' : 'needs-prf');
      const slot = slots.find((s) => s.credential === last.id);
      if (slot) {
        const k = await crypto.subtle.unwrapKey(
          'raw', unb64(slot.wrapped), await kek(last.prf), 'AES-KW', 'AES-GCM', false, ['encrypt', 'decrypt'],
        );
        await keep(k);
        return null;
      }
      if (slots.length) throw new Error('other-passkey');
      return fresh(last.id, last.prf);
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
