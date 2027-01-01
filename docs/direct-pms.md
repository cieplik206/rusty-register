# Rusty Register Direct dla agenta PMS

Dokument dotyczy zmian z 15 grudnia 2026. Punkty odniesienia, proponowany podział wypłat i tabela luk są w [audycie](direct-audit.md). Obowiązujące nazwy pól i ograniczenia są w [OpenAPI silnika](rest-v1.openapi.json) i w `bagistorust/docs/pms-mail.openapi.json`. Plan PMS pochodzi z `cieplik206/pms`, rewizja `eddb3b0`. Zakres po stronie sklepu nie obejmuje zmian w PMS.

## Uruchomienie

1. Udostępnij core i paczkę RMA z tego samego commita. Po publikacji odśwież zależność Git w Luvu przez `cargo update -p rusty-register`, sprawdź oba wpisy w `Cargo.lock` i wykonaj test z `--locked`. Dokładną rewizję silnika i RMA dla danej wersji sklepu wskazuje `bagistorust/Cargo.lock`.
2. Uruchom migracje core z 15 grudnia przed `2026_12_15_100000_direct_orders` Luvu. Luvu wymaga widoków i kolumn nowego core. Dla REST ustaw `RR_API_ENABLED=true`, dla zapisów administracyjnych `RR_API_WRITES=true`. `RR_API_SHOP` dotyczy ścieżek sklepowych. Zleć cyklicznie `rest:prune`, `rest:deliver` i `order-events:deliver`. Identyfikatory klientów, sekret webhooka i ustawienia poczty są oddzielne dla środowisk.
3. Wywołaj `POST /api/v1/oauth/token` z Basic klienta, `X-Channel: default` i formularzem `grant_type=client_credentials`. Kolejne żądania mają Bearer, ten sam X-Channel i dla ciała JSON nagłówek `Content-Type: application/json`. Token klienta działa godzinę. Zmiana zakresu, usunięcie lub wygaśnięcie klienta unieważnia stary dostęp. Do logów nie kopiuj kontaktów, linków klienta, tokenów i podpisów.
4. Wszystkie ścieżki w kolejnych tabelach są względem `/api/v1/admin`. Wartości typu `ord_42`, `line_8`, `var_9` i `itm_3` są odrębnymi identyfikatorami. Zachowuj numery handlowe, SKU i EAN jako tekst. Nie łącz sprzedaży na podstawie numeru.

Przykładowe utworzenie klienta tylko do odczytu. Wartość zmiennej jest skrótem SHA-256 losowego sekretu, nie samym sekretem. Dostęp do kontaktów nadaj jedynie procesowi obsługi zamówienia.

```sh
rest:client --name pms-read --channel default --sha256 "$PMS_CLIENT_SHA256" --scopes orders:read,orders:pii,inventory:read,products:read,changes:read --days 30
```

Dla klienta zapisującego nadaj wymagane prawa zapisu oraz odczytu tych samych zasobów. Po utracie odpowiedzi odczytaj operację tożsamością klienta, który dokonał zapisu. Po 48 godzinach klucz może zostać usunięty przez `rest:prune`, referencja dokumentu pozostaje trwała. Nie wpisuj do referencji danych osobowych.

## P0. Odczyt i synchronizacja

|Operacja|Uprawnienia|Wynik lub warunek|
|---|---|---|
|POST `/change-cursors` bez ciała|changes:read|Punkt początkowy i termin ważności|
|GET `/orders?expand=direct&origin=storefront&limit=100`|orders:read|Strona podsumowań w kanale, `next_cursor`|
|GET `/orders/{order_id}?expand=direct`|orders:read|DirectOrder z `revision`, stanami, liniami, cenami i historią|
|GET `/orders/{order_id}/contact?expand=direct&order_revision=7`|orders:read i orders:pii|Kupujący, billing, opcjonalny shipping, NIP, uwagi i wybór VAT|
|GET `/orders/{order_id}/transactions?order_revision=7`|orders:read|Transakcje, próby REST i saldo|
|GET `/changes?expand=direct&cursor=…&limit=100`|changes:read oraz odpowiedni zakres odczytu|Zmiany zamówień, pozycji stanów, dostępności i produktów|
|GET `/operations?reference=…`|orders:read, inventory:read lub products:read według rodzaju operacji|Potwierdzenie tego samego klienta w tym samym kanale|

Najpierw zapisz punkt początkowy, następnie pobierz wszystkie strony z tymi samymi filtrami, na końcu czytaj zmiany od zapisanego punktu. Dla list koniec oznacza `next_cursor=null`. W zmianach zapisuj kolejny kursor również przy `has_more=false`. Koduj kursor jako parametr URL. Paginacja ma domyślnie 50 i maksymalnie 100 wpisów. Zapisuj postęp atomowo z przetworzeniem strony. Deduplikuj przez `event_id`, a stan przez kanał, rodzaj, ID i rewizję. Nie zakładaj ciągłości numerów rewizji. Webhook zawiera metadane. Po jego otrzymaniu odczytaj zasób ponownie. Zmiana płatności, pozycji, RMA, faktu z Luvu albo wydania generuje zmianę zamówienia. Status wysyłki maila odpytuj osobno.

Do realizacji kwalifikuj wyłącznie `origin=storefront`. `historical` wynika z trybu importu lub mapowania Luvu, `admin` pochodzi z panelu, `integration` z pozostałych nowych zapisów. Starsze wpisy bez dowodu pochodzenia mają `unknown`. Zamówienia `historical` i `unknown` są tylko do odczytu: `allowed_actions` jest puste, a próba anulowania, wydania, rozliczenia lub zwrotu kończy się kodem 409. Zdarzenie usunięcia może mieć `origin=null`. Jeżeli zasób znika lub zmienia pochodzenie, zatrzymaj automatyczne działania dla tej sprzedaży. Po wygaśnięciu kursora (30 dni, HTTP 410), zmianie klienta albo zakresów zacznij od nowego punktu, pełnych list i porównania także wcześniej otwartych pozycji. Po przerwie z ważnym kursorem kontynuuj od ostatniej zatwierdzonej strony. W PMS pilnuj generacji konfiguracji i blokady równoległych zadań.

Kontakt, transakcje, przesyłki i zwroty odczytuj z rewizją pobranego zamówienia. Przy 409 pobierz komplet od początku. Brak uprawnień do kontaktu wstrzymuje realizację. Sklepowe `PUT /api/v1/shop/carts/{cart_id}/addresses` przyjmuje `email` kupującego oraz opcjonalne `buyer`, `buyer_note`, `invoice_requested`, osobne adresy i VAT ID w billing. Brak informacji o żądaniu to null. Uwagi realizacyjne z komentarzy są danymi wewnętrznymi. Numerów ulicy i lokalu nie należy odgadywać z nieustrukturyzowanej linii.

### Co niesie zamówienie

|Pole DirectOrder|Znaczenie|
|---|---|
|`customer`|`type` równe `guest` lub `account` oraz `id` konta. Dane osobowe są tylko w `/contact`|
|`currency`, `base_currency`|Waluta zakupu i waluta bazowa sklepu|
|`delivery.method`, `carrier`, `service`|Metoda dostawy, kod przewoźnika podany przez aplikację i nazwa usługi pokazana klientowi|
|`delivery.pickup_point`|Kod, nazwa i adres wybranego punktu odbioru, `null` przy dostawie pod adres|
|`delivery.expected_on`|Data dostawy obiecana przy zakupie, `null`, gdy sklep jej nie podał|
|`lines[].size`, `color`, `variant_description`|Cechy wariantu zapisane w chwili zakupu. Późniejsza zmiana katalogu ich nie zmienia|
|`lines[].ean`|EAN z chwili zakupu, `null`, gdy produkt go nie miał|
|`payment_attempt_ids`|Próby zapłaty z API i z wtyczek płatniczych. Sama próba nie oznacza wpłaty|
|`pms_hold`|Rezerwacja tego zakupu u właściciela zapasu, `null` przy starszych zamówieniach i w kanale bez wspólnych rezerwacji. Opis niżej|

Numer handlowy nadaje sklep. Ustawienie `sales.order_settings.order_number.order_number_start` wyznacza pierwszy numer, a numery pochodzą z sekwencji i mogą mieć luki. Numer importowany z innego systemu może się powtórzyć w innym kanale, dlatego kluczem pozostaje kanał i `id`.

### Rezerwacja u właściciela zapasu

Aplikacja, której zapas należy do innego systemu, rejestruje `sales::reservations::Authority` przez `reservations::register`. Silnik nie zna jego adresu ani protokołu. Bez rejestracji albo w kanale, którego `covers` nie obejmuje, zakup działa jak dotąd.

W objętym kanale zamówienie powstaje wyłącznie z przyznanej rezerwacji:

1. Kasa uruchamia składanie zamówienia w pętli `Admission`. Pierwszy przebieg kończy się przed utworzeniem zamówienia i wycofuje transakcję.
2. Silnik zapisuje próbę w `purchase_reservations` ze stałą referencją, składem i terminem, a potem poza transakcją pyta właściciela. Jeden koszyk ma najwyżej jedną otwartą próbę. Ponowienie po utracie odpowiedzi wysyła tę samą treść. Odmowa zamyka próbę dopiero wtedy, gdy na żadne jej żądanie nie brakuje odpowiedzi albo minął termin. Inna oferta czeka, aż poprzednia próba zostanie rozstrzygnięta.
3. Drugi przebieg tworzy zamówienie i rezerwacje linii z tej próby. Przyznana, a niewykorzystana rezerwacja zostaje oddana.
4. Przed każdym krokiem, który pozwala pobrać pieniądze, aplikacja wywołuje `reservations::authorize_payment`. `Allowed` oznacza zgodną rezerwację lokalną i świeże potwierdzenie `held`. Każda inna odpowiedź zatrzymuje płatność.
5. `reservations:reconcile` co minutę potwierdza wpłacone zakupy, oddaje porzucone i ponawia niepewne zdarzenia z tą samą referencją. Termin nie wystarcza do oddania zapasu. Operator musi wykluczać wpłatę, co wtyczka zgłasza przez `payment::gateways::register_exposure`. Brak takiego odczytu oznacza stan nieznany. `expire` wychodzi 30 sekund po terminie, bo zegary obu systemów mogą się różnić.
6. `reservations:overdue` wypisuje zaległe próby i te, które wymagają decyzji człowieka. Po rozstrzygnięciu u właściciela zapasu `reservations:reconcile --order 42` odczytuje jego wynik od razu i może ponowić odrzucone wcześniej zdarzenie z nową referencją. Próbę bez zamówienia wskazuje `--cart` z wartością z raportu.

`product_sale_holds` to osobny mechanizm. Wyłącza produkt ze sprzedaży i nie ma związku z rezerwacją konkretnego zakupu.

|Pole `pms_hold`|Znaczenie|
|---|---|
|`id`, `cart`|Identyfikator nadany przez właściciela i stała referencja zakupu|
|`status`, `version`, `expires_at`|Ostatni potwierdzony stan. Zmiana podnosi `revision` zamówienia i trafia do `/changes`|
|`lines[]`|Linia zakupu, linia zamówienia, linia, która trzyma zapas, jej wariant i ilość. Zestaw ma wpis na każdy składnik|

Realizację dopuszcza dopiero `confirmed`. Wcześniej `allowed_actions` nie zawiera `ship`, a kompletacja, przygotowanie i wydanie kończą się kodem 409.

|Kod 409|Znaczenie|
|---|---|
|`reservation_unconfirmed`|Właściciel zapasu nie potwierdził jeszcze rezerwacji|
|`reservation_review`|Różnica wymaga decyzji człowieka, np. wpłata po terminie|
|`reservation_indivisible`|Otwartą rezerwację można oddać tylko w całości|
|`out_of_stock`, `reservation_mismatch`, `reservation_unavailable`, `reservation_settling`, `reservation_payment_method`, `reservation_unsupported`|`POST /shop/carts/{cart_id}/checkout` nie utworzył zamówienia. Ten sam klucz można ponowić|

### Rozliczenie

Kwota ma postać `{"amount_minor":1230,"currency":"PLN","scale":2}`. Używaj liczb całkowitych. W linii `amounts` i `base_amounts` rozdzielają ceny jednostkowe od wartości całej linii. `final_gross = final_net + vat` zachodzi co do grosza. Przy cenach zawierających VAT rabat zmniejsza kwotę brutto, więc `final_gross` to wartość brutto linii po rabacie, a `net` i `discount` opisują linię przed nim. Podstawą dokumentu są pola `final_*`. Nie dodawaj ponownie składników zestawów, VAT, kuponu ani rabatu. Sprawdź w obu walutach

```text
suma(final_gross) + delivery_final + payment_fee
    − unallocated_discount_minor + difference_minor = total
```

Pola `unallocated_discount_minor` i `difference_minor` mogą mieć znak ujemny. Oba są wyrażone w jednostce najmniejszej. VAT linii i dostawy zaokrąglany jest osobno, dlatego

```text
suma(amounts.vat) + delivery_vat + vat_difference_minor = vat
```

Różnica do pół grosza na składnik jest zwykłym zaokrągleniem, większa wymaga uzgodnienia. Niezgodność lub niezerową różnicę skieruj do uzgodnienia. Silnik nie nalicza dziś osobnej dopłaty w standardowym koszyku. Zamówienie może zachować rzeczywiste `payment_fee` oraz `base_payment_fee` podane przy tworzeniu. Nie wyliczaj prowizji z różnicy. Historyczne braki EAN, kursu operatora i szczegółowego rozbicia rabatu na każdą regułę nie są uzupełniane z aktualnego katalogu.

Księguj tylko `items[].confirmed_payment` i `confirmed_refund`. Próba, wewnętrzne rozliczenie pozycji i zakup za pobraniem same nie potwierdzają wpłaty. Transakcje bramek są bazowe, przeliczenie wykorzystuje stosunek utrwalonych sum zamówienia. Wpłaty z tym samym operatorem/metodą i ID są deduplikowane w zamówieniu. `paid` jest kwotą wpłat przed zwrotami. `outstanding` i `overpaid` porównują ją z `due`, a `refunded` odczytuje się oddzielnie. Identyfikator pierwotnej transakcji może być pusty, jeśli źródło go nie podało. `attempts` zawiera próby REST oraz próby wtyczek, które zarejestrowały odczyt przez `payment::gateways::register_attempts`. Mają one `provider`, własny stan operatora w `state` i jego numer w `operator_transaction_id`. Do księgowania służą tylko `items`.

### Bezpieczny zapis i utracona odpowiedź

W żądaniach zmieniających stan przesyłaj `Idempotency-Key` (16–128 znaków), stałą unikatową `reference` w obrębie klienta i kanału oraz `expected_revision` dla zamówienia lub produktu. Utworzenie kursora wymaga tylko klucza. Zachowaj oryginalną ścieżkę, treść, wersje i klucz na ponowienie. Odczytaj `GET /operations?reference=issue-42-A`, a następnie aktualny zasób. Potwierdzenie operacji zawiera wynik z chwili zapisu. Brak wyniku przy trwającej transakcji nie wyklucza późniejszego zatwierdzenia.

|HTTP|Reakcja PMS|
|---|---|
|400, 422|Popraw parametr, kursor lub dane. Nie powtarzaj bez korekty|
|401, 403|Sprawdź klienta, kanał i uprawnienia, zatrzymaj niedozwoloną czynność|
|404|Sprawdź kanał, widoczność i klucz zasobu. Dla niepewnego zapisu ponów odczyt|
|409|Odczytaj `code` i stan. Konflikt wersji wymaga przeliczenia. `key_reused` lub `reference_reused` oznacza konflikt treści|
|410|Odtwórz synchronizację|
|412, 428|Odśwież stan i dostępność lub dostarcz If-Match|
|429|Odczekaj zgodnie z Retry-After|
|5xx, timeout|Wynik nieznany. Najpierw odczyt i uzgodnienie, ewentualnie identyczne ponowienie|

### Magazyn

|Operacja|Zakres|Znaczenie|
|---|---|---|
|GET `/inventory/items?expand=direct&sku=0001-A`|inventory:read|Strona pozycji z `revision`, `availability_revision`, `source_id`, fizyczną ilością, flagami aktywności i izolacji|
|GET `/inventory/items/{item_id}?expand=direct`|inventory:read|Aktualna pozycja i ETag do zapisu|
|GET `/inventory/availability/{variant_id}`|inventory:read|Pula aktywnych źródeł kanału, rezerwacja, niedobór i dostępność|
|GET `/inventory/variants/{variant_id}/reservations`|inventory:read i orders:read|Powiązanie z zamówieniem, linią sprzedaży i linią składnika magazynowego|
|PATCH `/inventory/items/{item_id}`|inventory:count|Ustawienie fizycznej ilości z If-Match i wersją puli|
|POST `/inventory/items/{item_id}/movements`|inventory:adjust|Oddzielny ruch ilościowy. Nie powtarzaj rozchodu przesyłki|

Przykładowy PATCH z nagłówkiem `If-Match: "itm_3-v7"` i własnym kluczem idempotencji

```json
{"reference":"count-3-001","on_hand":10,"availability_revision":11,"reason":"sync","counted_at":"2026-12-15T10:00:00Z"}
```

Starszy klient może pominąć wersję dostępności bez niedoboru. PMS musi przesyłać obie wersje za każdym razem. `pool_reserved` dotyczy całej puli. Nie sumuj go po źródłach. Przy `reconciled=false`, nieznanym składniku, stanie niezarządzanym lub współdzielonym źródle wstrzymaj automatyczną korektę. Ewentualny niedobór wymaga `acknowledge_shortage=true` i aktualnej wersji puli.

|Zdarzenie|Stan fizyczny|Rezerwacja sklepu|Dostępne|
|---|---:|---:|---:|
|Start|10|0|10|
|Zakup, następnie ten sam import do PMS|10|2|8|
|Wydanie pierwszej sztuki|9|1|8|
|Wydanie pozostałej sztuki|8|0|8|
|Zgoda na zwrot jednej sztuki|8|0|8|
|Fizyczne przyjęcie jednej sztuki|9|0|9|

Dla pojedynczego źródła, gdy PMS raportuje już 8 wolnych sztuk, dodaj wyłącznie potwierdzone pokrycie tej samej rezerwacji (2). Wynikiem fizycznym jest 10. Po obu wydaniach pokrycie wynosi 0. Anulowanie przed wydaniem zwalnia tylko niewydane, anulowane ilości. Odróżniaj linię zamówienia od składnika. Nie zwiększaj stanu na podstawie samej zgodności SKU.

## P1. Wydanie, nadanie i dokumenty

W tabeli `O` oznacza `/api/v1/admin/orders/{order_id}`. Wersje w przykładach są ilustracyjne. Za każdym razem odczytaj aktualną wartość, bo jedna operacja może zmienić rewizję wielokrotnie.

|Operacja|Zakres|Skutek i potwierdzenie|
|---|---|---|
|POST `O/preparations`|shipments:write|Zapis numeru i opcjonalnego linku bez ruchu i maila. Sprawdź `preparations` w DirectOrder|
|POST `O/fulfillment`|shipments:write|Zapis kroku. Sprawdź `operational_state`, `fulfillment_history` i daty przesyłki|
|POST `O/shipments`|shipments:write|Fizyczne wydanie, zmniejszenie stanu i rezerwacji, zwrot Receipt|
|GET `O/shipments?reference=issue-42-A&order_revision=18`|orders:read|Faktyczne przesyłki, bez filtra wszystkie paczki|
|GET `O/shipments/{shipment_id}?expand=direct`|orders:read|Package z pozycjami, usługą, trackingiem, źródłem i czasami|
|POST `O/invoices`|invoices:write|Rozliczenie wewnętrzne, bez wystawienia i publikacji dokumentu VAT|
|GET `O/{kind}/{document_id}`|orders:read|Pokwitowanie operacji REST dla shipments, invoices lub cancellations|

Dla pojedynczej paczki kolejno przygotuj etykietę i zarejestruj faktyczne wydanie. Użyj dwóch różnych referencji.

```json
{"reference":"label-42-A","expected_revision":7,"carrier":"DPD","service":"standard","tracking_number":"000123","tracking_url":"https://example.test/000123"}
```

```json
{"reference":"issue-42-A","expected_revision":8,"source_id":"src_1","vendor_id":"vendor_0","carrier":"DPD","tracking_number":"000123","preparation_reference":"label-42-A","lines":[{"order_line_id":"line_8","qty":1}]}
```

Pole `status` opisuje zamówienie, `payment_state` płatność, `fulfillment_state` wydane ilości. Pole `operational_state` opisuje faktyczny postęp. Kolejność pracy to `accepted → picking → packed → ready`. Po `on_hold` i `waiting_for_stock` wróć przez `accepted`. Kompletację dopuszcza opłacenie lub pobranie. Dla każdej wydanej paczki prześlij `dispatched`, następnie `delivered`. Nadanie wymaga numeru. Stan całego zamówienia osiąga te etapy po wszystkich wymaganych wydaniach i potwierdzeniach. Nie wysyłaj dowolnego statusu silnika.

`payment_state` porównuje wpłaty pomniejszone o zwroty z kwotą zamówienia. Zwrot nadpłaty zostawia więc stan `paid`. Dopóki nadpłata nie jest zwrócona, przejście dalej i przygotowanie wydania kończą się kodem 409 `overpayment_unsettled`. Zwróć nadwyżkę u operatora płatności i ponów z tą samą referencją.

Produkt może być wstrzymany ze sprzedaży (`product_sale_holds`), np. przez import z niejednoznacznym kodem. Jego dostępność wynosi wtedy 0 we wszystkich kanałach, a zgłaszane stany nadal się zapisują.

```json
{"reference":"handover-42-A","expected_revision":18,"stage":"dispatched","shipment_id":"ship_12","occurred_at":"2026-12-15T10:15:00Z"}
```

`first_handover` powstaje raz na zamówienie. Luvu widzi nadane paczki także przy użyciu REST. Dla dowodu pocztowego Luvu można zgłosić `parcel.dispatched` po wydaniu z tą samą referencją co wydanie, numerem, przewoźnikiem i linkiem. Sprawdź aktualną rewizję po każdym kanale zapisu. Nie próbuj drugi raz przejść do `dispatched`, jeżeli pakiet ma już datę. Starszy endpoint Luvu zachowuje możliwość zgłoszenia zewnętrznej paczki bez lokalnego wydania. W Direct zawsze najpierw wydawaj towar. Zakup etykiety, walidacja punktu dla usługi, druk i rzeczywiste przekazanie pozostają w PMS.

Dla linii pozostałych po rozliczeniach bramki wywołaj `O/invoices`, również w sprzedaży bez żądania VAT. W pełni zafakturowane wewnętrznie i wydane nieanulowane ilości umożliwiają `completed`. Nie wystawiaj ponownie rozliczenia wcześniejszego operatora. Porównaj `qty_invoiced`, `qty_shipped`, `qty_canceled` i `invoice_ids`. Dokument Fakturowni ma odrębne `doc_…`.

```json
{"reference":"settle-42","expected_revision":20,"series":"default","lines":[{"order_line_id":"line_8","qty":1}]}
```

### Luvu i komunikaty dla klienta

`POST /api/pms/v1/orders/{number}/mail-events` i `GET /api/pms/v1/orders/{number}/mail-events/{event}/{reference}` używają **numeru handlowego** z kanału default. Wymagają adresu z `LUVU_MAIL_PMS_IPS`, Bearer odpowiadającego `LUVU_MAIL_PMS_TOKEN_SHA256`, `X-PMS-Timestamp` w sekundach Unix z tolerancją 300 sekund i `X-PMS-Signature` w hex. Podpisz HMAC-SHA256 sekretem `LUVU_MAIL_PMS_SECRET` ciąg `timestamp + LF + ścieżka od /api + LF + oryginalne bajty ciała`. Bez parametrów zapytania. GET ma puste ciało. Do referencji używaj prostego segmentu URL bez ukośnika. Ponowienie wymaga tej samej treści, zdarzenia, numeru i referencji, ze świeżym podpisem. Przesyłaj opcjonalne dla starszych klientów `expected_revision`.

|Zdarzenie|Pola oprócz event, reference i wersji|Odczyt skutku|
|---|---|---|
|parcel.dispatched|carrier, tracking_number, tracking_url|Fakty paczki i wiadomość po pierwszym nadaniu|
|order.delivered|delivered_at|Data doręczenia i opóźniona prośba o ocenę. Przekaż po wszystkich paczkach|
|document.available|requested, kind, document_number, document_url|Przy true sprawdź document_id, link i numer. Przy false brak publikacji|
|payment.confirmed|amount, currency, method, opcjonalnie transaction_id|Pełna wpłata, np. rozliczone pobranie. Porównaj transactions, bez osobnej wiadomości za fakt PMS|
|refund.completed|amount, currency, method, transaction_id, original_transaction_id|Informacja o wykonanym zwrocie. Przekaż obydwa ID, jeżeli istnieją. Sprawdź saldo i wpis|
|order.status|state|Komunikat. Nie zmienia etapu magazynowego|
|order.delay|estimated_dispatch_date|Zapamiętana informacja z datą YYYY-MM-DD|

Tutaj kwota jest dziesiętna w głównej jednostce waluty, zgodnie ze starszym protokołem Luvu. `payment.confirmed` musi odpowiadać całej kwocie i walucie. Nie używaj go do dopłaty częściowej. Rodzaje dokumentów to `invoice`, `advance`, `final`, `correction`. Używaj linku klienta HTTPS z domeny Fakturowni bez klucza API.

```json
{"event":"document.available","reference":"vat-42","expected_revision":23,"requested":true,"kind":"invoice","document_number":"FV/42","document_url":"https://luvu.fakturownia.pl/invoice/example.pdf"}
```

Po 204 wykonaj np. `GET /api/pms/v1/orders/100042/mail-events/document.available/vat-42`. Sprawdź `accepted`, `recorded`, `effect_visible`, `facts`, `accepted_at`, `occurred_at`, `queued`, `notification`. Rozróżnij `pending`, `queued`, `sending`, `not_scheduled`, `failed`, `uncertain` i `accepted_by_provider`. Ostatni stan potwierdza udane przekazanie do transportu, bez gwarancji odebrania w skrzynce. Przy `uncertain` uzgodnij wynik z dostawcą. GET dotyczy potwierdzeń zapisanych od wdrożenia nowej migracji. Sprawdzaj niezależnie fakty sprzedaży przez REST.

## P2. Anulowania, zwroty, katalog

|Operacja|Zakres|Ograniczenia|
|---|---|---|
|POST `O/cancellations`|orders:cancel|Linie i ilości kwalifikujące się do anulowania nieopłaconego zamówienia przed nadaniem. Sprawdź pokwitowanie, ilości i rezerwacje|
|GET `O/returns?order_revision=…`|orders:read|Sprawy, linie, przyczyna, resolution, status i historia od migracji|
|POST `O/return-decisions`|orders:read i returns:write|Decyzja jako osobny wpis w historii. Bez narzucenia przejścia RMA, wypłaty i przyjęcia|
|POST `O/restocks`|orders:read, returns:write, inventory:adjust|Oddzielne przyjęcie do źródła wydania, proste pozycje vendor_0, kontrola limitów sprawy i wydania|
|GET `/products?sku=0001-A` lub `/products?ean=…`|products:read|Lista kanału z paginacją, relacją parent_id, variant_id, grupami, VAT i okresem promocji|
|GET `/products/{product_id}`|products:read|Odczyt bieżącej ceny i indeksów, z `expand=direct` cała karta|
|PATCH `/products/{product_id}/prices`|products:read i prices:write|Cena, promocja oraz ceny grup i ilości produktu lub wariantu simple, virtual albo downloadable z jednym kanałem|

Operacje na kartach opisuje rozdział „P3. Publikowanie katalogu”.

```json
{"reference":"restock-42","expected_revision":31,"return_id":"rma_12","return_line_id":"returnline_3","item_id":"itm_3","qty":1,"item_revision":12,"availability_revision":25}
```

Po przyjęciu sprawdź historię RMA oraz stan. Nie wysyłaj dodatkowego ruchu magazynowego. Wypłata, korekta, decyzja i przyjęcie to oddzielne czynności. Rzeczywiste wypłaty oraz nowe reguły anulowania po zapłacie czekają na zatwierdzenie podziału odpowiedzialności opisanego w audycie. Nie powtarzaj wypłaty po utracie jej odpowiedzi.

```json
{"reference":"price-42","expected_revision":5,"currency":"PLN","price_minor":12500,"special_minor":7500,"special_from":"2026-12-01","special_to":"2026-12-31"}
```

Cena musi być dodatnia i w walucie bazowej kanału. Promocja bez `special_minor` pozostaje bez zmian, jawne null usuwa ją, liczba zastępuje ją wraz z okresem. Okresy stosują reguły sklepu. Pole `tier_prices` zastępuje cały zestaw cen grup i ilości, brak pola zostawia go bez zmian. Produkty kilku kanałów i ceny rodziców złożonych są poza tym zakresem. Porównaj zapis, `group_prices` właściwej grupy, a po przeliczeniu koszyka kwotę z podatkiem i regułami koszyka. Zapis odświeża indeksy cenowe, płaski indeks produktu i historię najniższej ceny, zleca indeksowanie wyszukiwania core i czyści cache stron. Luvu ma osobny indeks Typesense PL/PLN. Weryfikuje zwrócone karty z bieżącą bazą, lecz aktualizacja zakresów i kolejności w Typesense wymaga osobnego `luvu:search:reindex`.

## P3. Publikowanie katalogu

System magazynowy zakłada kartę w sklepie, uzupełnia ją i włącza do sprzedaży. Sklep nadaje ID. SKU łączy oba systemy. Zapisuj ID karty i wariantu zwrócone przez sklep razem z ostatnią rewizją.

|Operacja|Zakres|Znaczenie|
|---|---|---|
|GET `/categories`|products:read|Drzewo kategorii kanału jako lista z `parent_id`|
|GET `/attribute-families`, `/attribute-families/{family_id}/attributes`|products:read|Atrybuty karty, ich typy, wymagalność i opcje|
|GET `/tax-categories`, `/customer-groups`|products:read|Wartości `tax_category_id` oraz `group_id`|
|POST `/attributes/{attribute_id}/options`|products:read i products:write|Nowa opcja atrybutu|
|POST `/products`|products:read i products:write, przy cenie także prices:write|Nowa karta, opcjonalnie z wariantami|
|POST `/products/{product_id}/variants`|jak wyżej|Kolejne warianty karty `configurable`|
|PATCH `/products/{product_id}`|products:read i products:write|Teksty, atrybuty i stawka VAT karty lub wariantu|
|PUT `/products/{product_id}/categories`|products:read i products:write|Pełny zestaw kategorii|
|POST `/products/{product_id}/images`|products:read i media:write|Jedno zdjęcie w treści żądania|
|PUT `/products/{product_id}/images`|products:read i media:write|Kolejność, teksty alternatywne i usuwanie zdjęć|
|PUT `/products/{product_id}/visibility`|products:read i products:write|Wycofanie ze sprzedaży i przywrócenie|

### Publikacja karty krok po kroku

1. Pobierz słowniki. Każda lista ma strony, czytaj do `next_cursor=null`. Atrybut z `localized=true` zapisuj w `translations` pod kodem języka, pozostałe w `attributes`. Atrybut z `writable=false` ma osobną operację albo jest zapisywany w panelu.
2. Dodaj brakujące opcje, na przykład nowy rozmiar.
3. Utwórz kartę z `active=false`. Karta `configurable` wymaga `super_attributes`. Jej warianty możesz przesłać od razu, do 100 w żądaniu, a resztę dodać następnym poleceniem.
4. Prześlij zdjęcia, po jednym w żądaniu. Podaj plik w base64 i jego SHA-256. Zdjęcia wariantu wysyłaj na ID wariantu.
5. Ustaw stan. Nowy wariant ma już pozycję magazynową z ilością 0. Znajdź ją przez `/inventory/items?variant_id=…` i zapisz ilość tak jak w rozdziale Magazyn.
6. Odczytaj kartę z `expand=direct` i porównaj ją z danymi źródłowymi.
7. Włącz sprzedaż przez `visibility` z `active=true`.

```json
{"reference":"card-0007","sku":"0007-A","type":"simple","family_id":"fam_1","translations":{"pl":{"name":"Lampa biurkowa","url_key":"lampa-biurkowa","short_description":"<p>Lampa na biurko.</p>","description":"<p>Lampa z regulacją.</p>"}},"attributes":{"weight":"1.2","color":"opt_3"},"category_ids":["cat_4"],"tax_category_id":1,"currency":"PLN","price_minor":12500}
```

```json
{"reference":"shirt-m","expected_revision":9,"currency":"PLN","variants":[{"sku":"SHIRT-M","options":{"size":"opt_7"},"price_minor":4900}]}
```

Odpowiedź zapisu zawiera `revision`. Użyj jej w następnym poleceniu dla tego samego produktu. Każdy wariant ma własną rewizję. Zmiana wariantu może podnieść także rewizję karty.

### Zasady danych

- SKU składa się z liter i cyfr rozdzielonych pojedynczym myślnikiem, do 127 znaków. SKU i EAN są tekstem, zera początkowe zostają. SKU nie można zmienić.
- Wariant bez własnych tekstów dostaje nazwę i opisy karty z chwili utworzenia. Jego `url_key` przyjmuje wartość SKU, a waga 0. Późniejsza zmiana tekstów karty nie zmienia wariantów. Stawka VAT karty obejmuje jej warianty.
- `null` usuwa wartość nieobowiązkową. Pole pominięte zostaje bez zmian.
- HTML w opisach przechodzi przez filtr. Porównuj treść odczytaną po zapisie, nie wysłaną.
- Zmiana `url_key` zakłada przekierowanie 301 ze starego adresu.
- Zdjęcie to JPEG, PNG, WebP lub BMP do 8 MiB, z bokiem do 8192 px i do 40 mln pikseli. Mniejsze wersje powstają w kolejce `media`.
- Wycofanie nie usuwa produktu. Zostają ID, zamówienia, zdjęcia i stany. Wariantu nie można usunąć przez API. Wycofany wariant nadal zajmuje swoje SKU i zestaw opcji.
- Produkt przypisany do kilku kanałów zmienia się tylko w panelu. API zwraca `shared_product`, a przy cenie `shared_or_composite_price`.

### Powtórzenie polecenia

|Sytuacja|Wynik|
|---|---|
|To samo polecenie z tą samą `reference`|Pierwsza odpowiedź. Nic nie zmienia się drugi raz|
|Brak odpowiedzi|`GET /operations?reference=…` tym samym klientem. 404 oznacza, że zapisu jeszcze nie ma, ponów identyczne żądanie|
|Nowe polecenie z istniejącym SKU|409 `sku_exists`. W `existing` jest ID i rewizja, przejdź do aktualizacji|
|Nowy wariant z zajętym zestawem opcji|409 `variant_exists` z ID i rewizją wariantu|
|Istniejąca nazwa opcji|409 `option_exists` z ID opcji|
|Ten sam plik na tej samej karcie|200 i `created=false` z ID istniejącego zdjęcia|
|Dwa systemy tworzą to samo SKU jednocześnie|Jeden dostaje 201, drugi 409 `sku_exists`|

### Błędy publikacji

|Kod|Reakcja|
|---|---|
|`product_revision_changed`|Produkt zmienił się po odczycie. Pobierz go, porównaj i ponów z nową referencją. Aktualna rewizja jest w `current_revision`|
|`product_incomplete`|Uzupełnij pola wymienione w `errors`. Pola tekstowe są wymagane w domyślnym języku kanału|
|`url_key_exists`, `attribute_not_unique`|Wartość ma inny produkt lub kategoria. Wybierz inną|
|`sku_unavailable`|SKU zajmuje produkt innego kanału. Wymaga decyzji w panelu|
|`invalid_attribute`, `invalid_option`, `invalid_category`, `invalid_family`, `invalid_super_attribute`, `invalid_locale`, `invalid_tax_category`, `invalid_customer_group`|Słownik jest nieaktualny albo wartość ma zły typ. `errors[].pointer` wskazuje pole|
|`invalid_sku`, `invalid_image`, `unknown_image`|Popraw SKU, plik lub listę zdjęć|
|`base_currency_required`|Podaj cenę w walucie bazowej kanału|
|`no_inventory_source`|Kanał nie ma aktywnego magazynu. Ustaw go w panelu|
|`card_required`|Operacja dotyczy karty, a podano wariant lub kartę innego typu|
|413|Żądanie jest za duże. Limit to 12 MiB dla zdjęcia i 1 MiB dla pozostałych operacji|

Jedno polecenie zostawia jedną zmianę każdego produktu w `/changes`. Zmiana kategorii, zdjęcia i listy wariantów jest zmianą karty. Zmiany w panelu trafiają do tego samego strumienia.

## Dowody i granice odbioru

Wykorzystano PostgreSQL 17.12 na localhost, Rust 1.100.1, dwie odrębne testowe bazy aplikacji i testy HTTP. Testy integracji z PMS sprawdzają stronę sklepu. Wymagania obejmujące działanie drugiego systemu, operatora lub przewoźnika mają osobną kolumnę. Przy testach dokumentów log biblioteki PDF informował o zastępczej czcionce dla Arial. Nie weryfikowano wyglądu wydruków. Dodatkowe ścieżki interfejsu klienta opisuje `bagistorust/docs/storefront-orders.openapi.json`.

|Scenariusz planu|Sprawdzenie lokalne po stronie sklepu|Pozostaje w PMS lub na stagingu|
|---|---|---|
|T01|Mapowanie historii IdoSell, blokada komunikatu i filtr origin w Luvu|Zbieżny numer w drugim systemie i jedna karta sprzedaży|
|T02|Zakup między stronami, ponowny odczyt zmiany i powtórzenie podpisanego webhooka|Dwa zadania importu i transakcyjny zapis kursora w PMS|
|T03|Aktualizacja adresu, 409 na starym odczycie, nowa wersja, odmowa bez orders:pii|Alert dla operatora|
|T04|Unieważnienie klienta, wygaśnięcie kursora po 30 dniach i odczyt stron|Pełne odtworzenie i uzgodnienie otwartych kart po przerwie|
|T05|Dwie linie 0001-A, rozliczenie VAT, kupon, rabat i dostawa, wyszukanie EAN z zerami|Reguły mapowania produktów i blokada braku powiązania|
|T06|Dane transakcji zgodne z wtyczkami Paynow (w tym BLIK, karta, przelew), Przelewy24, InPost Pay, moneytransfer i pobranie. Próba, wpłata, duplikat, waluty i częściowy zwrot|Rzeczywiste odpowiedzi środowisk testowych operatorów i księgowanie PMS|
|T07|Pobranie, duplikat, weryfikacja salda w koncie klienta i przez REST|Rozrachunek z przewoźnikiem|
|T08|Dwie transakcje sprzedaży o ostatnią sztukę pod blokadą. Osobno HTTP z równoległymi żądaniami jednego koszyka|Dwa niezależne koszyki HTTP, pomiar opóźnień między kanałami|
|T09|10 fizycznych, 2 rezerwacje, dostępność 8, 412 po samej zmianie rezerwacji i dwa wydania po sztuce|Uzgodnienie magazynu z wieloma kanałami PMS|
|T10|Wybór punktu, zmiana podczas zakupu, zapis punktu mobilnego, kurier, przygotowanie bez rozchodu|Zakup etykiety, ponowienie druku i błędy przewoźnika|
|T11|Odczyt wydania po referencji bez użycia odpowiedzi, dwie paczki, tracking, daty, jedno powiadomienie|Awaria sieci po zatwierdzeniu i potwierdzenie przewoźnika|
|T12|Faktura i korekta na koncie, blokada obcego klienta, niedozwolonego URL i duplikatu, zakończenie sprzedaży bez VAT|Fakturownia, KSeF, faktury zaliczkowe i końcowe u dostawcy, skrzynka testowa|
|T13|Częściowe i pełne anulowanie przed wysyłką, ochrona drugiej rezerwacji, odmowa po nadaniu|Reguły zamówień opłaconych|
|T14|RMA, decyzja i osobny ruch fizyczny, odmowa powtórnego przyjęcia, raport zwrotu częściowego i pełnego|Równoległa reklamacja, zatwierdzenie polityki i uzgodnienie rzeczywistej wypłaty|
|T15|Izolacja dwóch kanałów, cofnięte uprawnienia, odczyt dowodu operacji i wymagane podpisy|Pauza i zmiana generacji konfiguracji zadań PMS|
|T16|Cena regularna, promocja, indeks grupy, koszyk USD, konflikt wersji i niezmienność starszej linii|Inne grupy, waluty, przejście granicy okresu promocji i przebudowa Typesense|

### Odtworzenie testów

Użyj pustych baz testowych PostgreSQL z prawem tworzenia baz i ustaw `TEST_DATABASE_URL` osobno dla każdego repozytorium. Do weryfikacji opublikowanej wersji użyj `cargo test --locked` bez lokalnego nadpisania zależności. Przed publikacją testuj w kopii aplikacji z wpisem w `.cargo/config.local.toml`, dostosowując ścieżki.

```toml
[patch."https://github.com/cieplik206/rusty-register.git"]
rusty-register = { path = "/workspace/rusty-register" }
rusty-register-rma = { path = "/workspace/rusty-register/crates/rusty-register-rma" }
```

W tej kopii pierwsze lokalne rozwiązanie zależności Cargo zmienia tylko dwa wpisy źródłowe. Następne przebiegi korzystają z lokalnego locka. Przygotuj zasoby przez `rusty-register:publish`, `npm ci` i `npm run build:storefront`. Wskaż lokalną binarkę aplikacji w `CHECKOUT_TEST_BIN`. Test konkurencji wymaga PostgreSQL na 127.0.0.1, polecenia `psql` i wolnego portu 8147. Uruchamia serwer testowy i lokalny serwer punktów odbioru. Przelewy24 działa w trybie symulatora.

|Repozytorium|Zestaw|Wynik lokalny|
|---|---|---|
|rusty-register|`cargo test --locked --test rest`|13/13|
|rusty-register|`cargo test --locked --test sales`|76/76|
|rusty-register|`cargo test --locked --test checkout`|178/178|
|rusty-register|`cargo test --locked -p rusty-register-rma`|13/13|
|bagistorust|`cargo test --locked --test store_integrations` z lokalnym core|5/5|
|bagistorust|`cargo test --locked --test customer_links --test staging_password --test storefront_locker` z lokalnym core|15/15|
|bagistorust|`node --test tests/checkout*.test.mjs`|20/20 wraz z podtestami|

W obu repozytoriach przeszły `cargo fmt --all --check` oraz `git diff --check`. Zweryfikowano lokalne odwołania, unikalność operationId, zadeklarowane zakresy i przykłady schematów w trzech plikach OpenAPI. Zgodność metod, tras i zakresów REST v1 z kontraktem sprawdza test `rest`, obecnie dla 57 operacji.

**Staging i produkcja.** Nie wykonano wdrożenia, testów na zdalnym stagingu, wywołań produkcyjnych, zakupu etykiet, publikacji w Fakturowni ani operacji finansowych. Testy `staging_password` dotyczą lokalnej konfiguracji middleware. Poczta korzystała z transportu testowego. Nadal potrzebne są testy z adapterem PMS oraz zatwierdzenie zasad anulowań i wypłat.
