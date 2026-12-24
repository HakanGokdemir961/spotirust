// Spotirust Jam sunucusu. Müzik taşımaz: yalnızca çalan şarkının kimliğini ve
// konumunu odadakilere iletir. Oda, Jam bitince veya 15 dakika boş kalınca silinir.
import { DurableObject } from "cloudflare:workers";

const KOD = /^[A-HJKMNP-Z2-9]{12}$/;
const ANAHTAR = /^[A-Za-z0-9]{32}$/;
const EN_FAZLA_KISI = 10;
const EN_UZUN_MESAJ = 2048;
const BOS_KALMA = 15 * 60 * 1000;

export default {
  async fetch(istek, env) {
    const url = new URL(istek.url);
    const kod = url.pathname.match(/^\/oda\/([^/]+)$/)?.[1];
    if (!kod) return new Response("Spotirust Jam");
    if (!KOD.test(kod)) return new Response("Geçersiz kod", { status: 400 });
    if (istek.headers.get("Upgrade")?.toLowerCase() !== "websocket") {
      return new Response("WebSocket gerekli", { status: 426 });
    }
    return env.ODALAR.get(env.ODALAR.idFromName(kod)).fetch(istek);
  },
};

export class Oda extends DurableObject {
  constructor(ctx, env) {
    super(ctx, env);
    // Uyuyan odayı uyandırmadan yanıtlanır.
    ctx.setWebSocketAutoResponse(
      new WebSocketRequestResponsePair('{"t":"ping"}', '{"t":"pong"}'),
    );
  }

  async fetch(istek) {
    const anahtar = new URL(istek.url).searchParams.get("ev");
    const [istemci, sunucu] = Object.values(new WebSocketPair());
    const yanit = () => new Response(null, { status: 101, webSocket: istemci });
    const reddet = (neden) => {
      sunucu.accept();
      sunucu.send(JSON.stringify({ t: neden }));
      sunucu.close(1000, neden);
      return yanit();
    };

    const kayitli = await this.ctx.storage.get("anahtar");
    if (anahtar !== null) {
      if (!ANAHTAR.test(anahtar) || (kayitli && kayitli !== anahtar)) return reddet("yok");
      if (!kayitli) await this.ctx.storage.put("anahtar", anahtar);
      // Yeniden bağlanan ev sahibinin eski bağlantısı kapanır.
      for (const eski of this.ctx.getWebSockets("ev")) eski.close(1000, "yeni");
    } else {
      if (!kayitli) return reddet("yok");
      if (this.kisiler().length >= EN_FAZLA_KISI) return reddet("dolu");
    }

    this.ctx.acceptWebSocket(sunucu, [anahtar !== null ? "ev" : "konuk"]);
    await this.ctx.storage.deleteAlarm();
    if (anahtar === null) {
      const durum = await this.ctx.storage.get("durum");
      if (durum) sunucu.send(this.durumMetni(durum));
    }
    this.kisiSayisi();
    return yanit();
  }

  async webSocketMessage(ws, metin) {
    if (typeof metin !== "string" || metin.length > EN_UZUN_MESAJ || this.cokSik(ws)) return;
    let m;
    try {
      m = JSON.parse(metin);
    } catch {
      return;
    }
    const ev = this.ctx.getTags(ws).includes("ev");
    if (ev && m?.t === "durum") {
      const durum = {
        uri: String(m.uri ?? "").slice(0, 100),
        ad: String(m.ad ?? "").slice(0, 200),
        sanatci: String(m.sanatci ?? "").slice(0, 200),
        konum: Math.max(0, Number(m.konum) || 0),
        caliyor: m.caliyor === true,
        an: Date.now(),
      };
      await this.ctx.storage.put("durum", durum);
      this.gonder("konuk", this.durumMetni(durum));
    } else if (ev && m?.t === "bitir") {
      this.gonder("konuk", '{"t":"bitti"}');
      for (const k of this.ctx.getWebSockets()) k.close(1000, "bitti");
      await this.ctx.storage.deleteAlarm();
      await this.ctx.storage.deleteAll();
    } else if (!ev && m?.t === "ekle") {
      this.gonder("ev", JSON.stringify({ t: "ekle", uri: String(m.uri ?? "").slice(0, 100) }));
    }
  }

  async webSocketClose(ws) {
    await this.ayrildi(ws);
  }
  async webSocketError(ws) {
    await this.ayrildi(ws);
  }
  async alarm() {
    if (this.kisiler().length === 0) await this.ctx.storage.deleteAll();
  }

  async ayrildi(ws) {
    this.kisiSayisi(ws);
    if (this.kisiler(ws).length === 0 && (await this.ctx.storage.get("anahtar"))) {
      await this.ctx.storage.setAlarm(Date.now() + BOS_KALMA);
    }
  }
  kisiler(haric) {
    return this.ctx
      .getWebSockets()
      .filter((k) => k !== haric && k.readyState === WebSocket.READY_STATE_OPEN);
  }
  /// Şarkının ne kadar önce bu konumda olduğu. Böylece saatlerin aynı olması gerekmez.
  durumMetni({ an, ...durum }) {
    return JSON.stringify({ t: "durum", ...durum, yas: Date.now() - an });
  }
  kisiSayisi(haric) {
    const liste = this.kisiler(haric);
    const metin = JSON.stringify({ t: "kisi", sayi: liste.length });
    for (const k of liste) k.send(metin);
  }
  gonder(kime, metin) {
    for (const k of this.ctx.getWebSockets(kime)) {
      try {
        k.send(metin);
      } catch {
        // Kapanmakta olan bağlantı.
      }
    }
  }
  /// Kişi başına 10 saniyede en fazla 30 mesaj.
  cokSik(ws) {
    const simdi = Date.now();
    let { bas = simdi, n = 0 } = ws.deserializeAttachment() ?? {};
    if (simdi - bas > 10000) [bas, n] = [simdi, 0];
    ws.serializeAttachment({ bas, n: n + 1 });
    return n >= 30;
  }
}
