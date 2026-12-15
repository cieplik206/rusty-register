# Audyt przed zmianami w REST v1

15 grudnia 2026. Drzewa work bez zmian, po jednym worktree. HEAD i zdalne main sprawdzone przez git ls-remote, lokalnie brak refów origin/main. Silnik 77839eda577754bee3f7fd0e3e494bf4cbcd935b, Luvu a306cc0e37bc051dafcf230733976c5b70f9490d. Cargo.lock Luvu wskazuje ten sam silnik. Oba projekty mają laravel-rust 0.3.0.

Przeanalizowano akcje IdoSell Direct w cieplik206/pms (3071a09) oraz opublikowany w trakcie audytu plan docs/plans/not-implemented/sales/rusty-register-direct-plan.html z main (eddb3b0), wraz ze scenariuszami T01–T16. MapIdoSellOrderSnapshotAction porównuje kwoty i blokuje niekompletną projekcję, MapIdoSellPaymentsAction deduplikuje potwierdzone wpłaty, ReconcileIdoSellDirectEffectAction wymaga GET po zapisie. ResolveIdoSellReservedStockAction zalicza jedynie pokryte rezerwacje tego samego zamówienia i wszystkich składników. InvoiceWorkflowBuilder rozdziela wystawienie od publikacji po obsłudze KSeF. Nie przenosimy przejęcia zamówień ani ścieżek BaseLinkera.

Ścieżki względem /api/v1/admin, z wyjątkiem wskazanych integracji aplikacji. Tabela opisuje propozycje przed implementacją. Stan końcowy i ograniczenia podaje dokument przekazania.

|Funkcja|Istnieje|Brak|Miejsce|Proponowany kontrakt|Priorytet|Odbiór|
|---|---|---|---|---|---|---|
|Zamówienia|Lista, ID, trzy stany, rewizja, order_events|Źródło, daty, historia, język|sales/transformers, order_creation, rest/orders, migracja Luvu|GET orders?origin=storefront, orders/{id}|P0|Import oznaczony z mapy Luvu, nie trafia do realizacji|
|Kontakty|Adresy, email, kontrola wersji i PII|Firma, VAT, oddzielne role, jawny wybór, uwagi|checkout/cart_address, transformers, REST shop, checkout.js|PUT shop/carts/{id}/addresses i GET orders/{id}/contact?order_revision=…|P0|NIP po zakupie, bez danych osobowych w strumieniu, 409 po zmianie|
|Ceny linii|OrderItem, gross, ilości|SKU dziecka, EAN, VAT, skład zestawu, kwoty bazowe|rest/orders, checkout/quote|lines, totals, base_totals|P0|Suma po rabacie plus dostawa i korekta zaokrąglenia daje total|
|Wpłaty|Próby, order_transactions, zewnętrzne fakty Luvu|Wspólne saldo, historia, zwroty, przeliczenie walut|Widok SQL, rest/orders, luvu_order_payments|GET orders/{id}/transactions|P0|Próba nie zwiększa wpłat, COD i duplikat liczone raz|
|Rezerwacje|qty_reserved, agregat kanału, ETag|Przypisanie do zamówień, SKU, kontrola dostępności bez niedoboru|rest/inventory, sales/order_items|GET inventory/variants/{id}/reservations, PATCH inventory/items/{id}|P0|10 → 8 → 8, konflikt po zmianie rezerwacji|
|Uzgodnienie|Blokada i trwałe potwierdzenie|Odczyt po referencji|rest/commands|GET operations?reference=…|P0|Odzyskanie po utracie odpowiedzi w obrębie klienta i kanału|
|Synchronizacja|Kursor 30 dni, webhook|Zmiany faktów, podzasobów i katalogu|migracje, rest/changes|GET changes, pełny skan od nowego kursora|P0|Odtworzenie po przerwie, również po utracie powiadomień|
|Przesyłki|POST wydaje towar, GET zwraca pokwitowanie|Przygotowanie, odczyt rzeczywistych pozycji i trackingu, daty|rest/orders, sales/shipments, outbox|GET shipments, POST preparations oraz etapy po wydaniu|P1|Dwie paczki, sam numer nie wydaje towaru i nie powiadamia|
|Realizacja|Stan finansowy, logistyczny, order.status w poczcie|Trwałe etapy pracy|rest/orders, Luvu widok klienta|POST orders/{id}/fulfillment|P1|Brak obejścia blokad, historia zmian|
|Rozliczenia|POST invoices, completed wymaga ilości zafakturowanych i wysłanych|Rozróżnienie publikacji i zamknięcia|sales/orders, Luvu order_mail|invoices dla rozliczeń, document.available dla publikacji|P1|Zamknięcie bez faktury VAT, odczyt faktury i korekty|
|Zdarzenia|HMAC, IP, token, kolejka, stan SMTP|Niezależne potwierdzenie, rozróżnienie niepewności|Luvu fulfillment_mail i order_mail|GET /api/pms/v1/orders/{number}/mail-events/{reference}|P1|Odczyt po 204, ochrona przed duplikatem|
|RMA|RMA, anulowanie nieopłaconych, refunds|Odczyt szczegółów, decyzje, oddzielne przyjęcie|rest/orders, RMA, inventory|GET returns, decyzja i odrębne przyjęcie|P2|Decyzja nie zmienia stanu ani pieniędzy|
|Katalog|Publiczne produkty, EAV, indeksy cen|Lista admin, SKU/EAN, warunkowa cena|product, rest, indexers|GET products, PATCH products/{id}/prices|P2|Cena sprawdzalna w indeksie i wycenie koszyka, izolacja kanałów|
|Kontrakt|OpenAPI 3.1.1 i testy HTTP|Nowe schematy, przykłady i testy regresji|docs, tests/rest.rs, Luvu tests|OpenAPI i instrukcja integracji|P0–P2|Testy na izolowanym PostgreSQL, oddzielna weryfikacja stagingu|

W checkout/quote.rs kwota koszyka to suma netto pozycji, podatku i dostawy brutto pomniejszona o rabaty pozycji i dostawy. Brak osobnej dopłaty w tym kalkulatorze i w przypiętych pluginach. Różnicy rozliczenia nie można interpretować jako prowizji. Kwoty order_transactions są bazowe, a dotychczasowe summaries porównuje je z grand_total. Importer historii Luvu wyłącza outbox i zapisuje identyfikator w luvu_idosell_orders.

## Propozycja do uzgodnienia przed uruchomieniem wypłat

PMS rejestruje decyzję operatora i jedną referencję. Dla każdej metody należy wskazać jednego wykonawcę polecenia wypłaty (PMS albo sklep), który uzgadnia wynik z operatorem płatności po identyfikatorze i nie powtarza zlecenia o nieznanym wyniku. Dla płatności online proponuję wykonanie przez sklep na polecenie PMS przy użyciu oryginalnej bramki. Dla pobrań proponuję wykonanie przelewu przez PMS. W obu przypadkach druga strona tylko odczytuje potwierdzenie. refund.completed jest informacją o wykonanej operacji. Zgoda na RMA, anulowanie i przyjęcie fizyczne są osobne. Do uzgodnienia pozostają wykonawca per metoda, dopuszczalne anulowania po zapłacie i reguły decyzji o zwrotach.
