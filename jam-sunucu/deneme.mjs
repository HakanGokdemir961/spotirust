// Çalışan bir sunucuyu dener: node deneme.mjs ws://127.0.0.1:8787
import assert from "node:assert/strict";
const adres = process.argv[2];
const harf = "ABCDEFGHJKMNPQRSTUVWXYZ23456789";
const kod = Array.from({ length: 12 }, () => harf[Math.floor(Math.random() * harf.length)]).join("");
const ev = "a".repeat(32);

function baglan(yol) {
  const ws = new WebSocket(`${adres}/oda/${yol}`);
  const gelen = [];
  let uyan = () => {};
  ws.onmessage = (e) => (gelen.push(JSON.parse(e.data)), uyan());
  const acik = new Promise((ok, hata) => ((ws.onopen = ok), (ws.onerror = hata)));
  const bekle = async (t, kosul = () => true) => {
    const son = Date.now() + 5000;
    for (;;) {
      const i = gelen.findIndex((m) => m.t === t && kosul(m));
      if (i >= 0) return gelen.splice(i, 1)[0];
      assert(Date.now() < son, `${t} gelmedi: ${JSON.stringify(gelen)}`);
      await new Promise((ok) => ((uyan = ok), setTimeout(ok, 200)));
    }
  };
  return { ws, acik, bekle, yolla: (m) => ws.send(JSON.stringify(m)) };
}

const yabanci = baglan(kod);
await yabanci.bekle("yok");
const sahip = baglan(`${kod}?ev=${ev}`);
await sahip.bekle("kisi", (m) => m.sayi === 1);
const sahte = baglan(`${kod}?ev=${"b".repeat(32)}`);
await sahte.bekle("yok");
sahip.yolla({ t: "durum", uri: "spotify:track:abc", ad: "Kıyı", sanatci: "Ada", konum: 5000, caliyor: true });
await new Promise((ok) => setTimeout(ok, 300));

const konuk = baglan(kod);
const ilk = await konuk.bekle("durum");
assert.equal(ilk.uri, "spotify:track:abc");
assert.equal(ilk.ad, "Kıyı");
assert(ilk.yas >= 200 && ilk.yas < 5000, `yaş ${ilk.yas}`);
await sahip.bekle("kisi", (m) => m.sayi === 2);
konuk.yolla({ t: "ekle", uri: "spotify:track:xyz" });
assert.equal((await sahip.bekle("ekle")).uri, "spotify:track:xyz");
// Konuk durumu değiştiremez.
konuk.yolla({ t: "durum", uri: "spotify:track:kotu" });
sahip.yolla({ t: "durum", uri: "spotify:track:abc", konum: 9000, caliyor: false });
assert.equal((await konuk.bekle("durum")).konum, 9000);
konuk.yolla({ t: "ping" });
await konuk.bekle("pong");
// Ev sahibi aynı anahtarla geri dönebilir.
sahip.ws.close();
await konuk.bekle("kisi", (m) => m.sayi === 1);
const donen = baglan(`${kod}?ev=${ev}`);
await konuk.bekle("kisi", (m) => m.sayi === 2);
await donen.acik;
donen.yolla({ t: "bitir" });
await konuk.bekle("bitti");
await baglan(kod).bekle("yok");
console.log("Jam sunucusu çalışıyor.");
process.exit(0);
