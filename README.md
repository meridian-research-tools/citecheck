# CiteCheck (v1.0.2)

**Yerel Öncelikli (Local-First) Akademik Kaynakça ve Atıf Doğrulama Uygulaması**  
*Local, evidence-based reference & citation verification for `.docx`, `.md`, `.bib`, and `.ris`.*

- **Publisher:** Meridian Suite
- **Copyright:** Copyright (C) 2026 Meridian Suite Contributors
- **License:** GNU General Public License v3.0 or later (`GPL-3.0-or-later`) — see [LICENSE](LICENSE).

---

## 1. Vizyon ve İlkeler

- **Tamamen Ücretsiz ve Açık Kaynak (`GPL-3.0-or-later`):** Abonelik, lisans anahtarı, ödeme duvarı, hesap açma veya telemetri içermez.
- **Yargı Değil, Kanıt:** Uygulama hiçbir zaman *"Bu atıf sahtedir"* veya *"Yapay zekâ uydurmasıdır"* hükmü vermez. Yalnızca doğrulanabilir inceleme sinyalleri üretir:
  - `Verified` (Doğrulandı)
  - `DOI Not Found` (DOI Bulunamadı)
  - `Metadata Mismatch` (Metadata Uyuşmazlığı)
  - `Retracted` (Geri Çekilmiş — Retraction Watch / Crossref / OpenAlex / PubMed)
  - `Unverified` (Doğrulanamadı — *"Uluslararası dizinlerde bulunamadı — manuel kontrol önerilir"*)
  - `Early View Year Difference` (Erken Görünüm Yıl Farkı — `published-online` vs `published-print`)
  - `In-Text / Reference Mismatch` (Metin İçi ↔ Kaynakça Eksikleri)
- **Salt Okunur Güvenlik:** Kullanıcının orijinal `.docx` veya `.md` dosyasını asla değiştirmez; yalnızca okur ve raporlar.
- **KVKK ve Veri Minimizasyonu:** Belgenin tam metni, dosya yolu veya yazar kimliği asla dışarı gönderilmez. Yalnızca ayrıştırılmış DOI veya bibliyografik `başlık / ilk yazar soyadı / yıl` sorgusu doğrudan kullanıcının bilgisayarından **Crossref**, **OpenAlex**, **PubMed (NCBI E-utilities)** ve **DataCite** açık API'lerine gider. Hiçbir sağlayıcıdan özet (`abstract`) veya tam metin PDF çekilmez.

---

## 2. Derleme ve Test Komutları

```powershell
# Arayüz tip denetimi ve birim testleri
pnpm check
pnpm test

# Tüm Rust çalışma alanı birim ve entegrasyon testleri
cargo test --workspace

# Windows x64 NSIS kurulum paketi (-x64-setup.exe) üretimi
pnpm tauri build
```

---

> *Bu rapor kamuya açık bibliyografik dizinlere (Crossref, OpenAlex, PubMed, DataCite) dayalı otomatik bir ön inceleme sinyalidir; kesin hüküm yerine geçmez.*
