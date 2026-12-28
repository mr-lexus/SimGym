# Каталог автомобилей для старта с ходу

[Каталог](../src-tauri/resources/rolling-cars.json) содержит 112 записей для девяти профилей. «Универсальный» открывает этот же список. У каждой версии машины свой идентификатор с префиксом игры и класса. Одна запись применяется к обеим техникам.

Характеристики служат исходными данными [тренировочной модели](rolling-physics.md). По комплекту из двух стартов на каждой модели сверка с играми ещё не проведена. В частности, опубликованные мощность и масса не позволяют восстановить кривую тяги по оборотам или прогрев тормозов.

| Игра | Классы и число записей | Состав |
| --- | --- | --- |
| ACC | GT3 — 31, GT4 — 11, GT2 — 6 | [Kunos](https://assettocorsa.gg/assetto-corsa-competizione/), [GT2 Pack](https://assettocorsa.gg/the-gt2-pack-dlc/), [Lexus RC F GT3](https://assettocorsa.gg/1-0-8-is-out-now-on-steam/), [классы в ACC](https://www.fullgripmotorsport.com/bop) |
| AC | GT3 — 11 | [Официальные машины Kunos](https://assettocorsa.gg/assetto-corsa/) без модов, монокубков и машин SP-X |
| iRacing | GT3 — 21, GT4 — 7 | [Каталог iRacing](https://www.iracing.com/cars/) с историческими машинами Legacy. Включена версия [RUF Track из GT3 Challenge](https://www.iracing.com/the-gt3-challenge-is-here/). Доступность в конкретной серии может отличаться. |
| LMU | LMGT3 — 10, Hypercar — 14, LMP2 ELMS — 1 | [Каталог LMU](https://lemansultimate.com/cars/). У Peugeot 9X8 и 9X8 Evo разный баланс. Для Oreca используется только вариант ELMS. |

## Поля и единицы

В поле `url` каждой записи указана основная ссылка. Дополнительные источники по отдельным полям приведены ниже. Масса `mass_kg` сохраняет условия взвешивания источника. Мощность `power_kw` указана в кВт. Для значений в bhp и механических hp использован коэффициент 0,7457 с округлением до целого кВт. Округление не повышает точность исходной оценки. Поле `turbo` обозначает наличие турбокомпрессора.

`rpm` — обороты максимальной мощности. Если значение неизвестно, стоит `null`. В отдельном поле `rpm_limit` хранится предел оборотов. Это дополнительный ориентир для шкалы тахометра при отсутствии `rpm`. Источники предела оборотов — строка RPM LIMIT на странице 4 руководств iRacing, [таблица LMU для Oreca ELMS](https://lemansultimate.com/wp-content/uploads/2026/12/LMU_BOP_1.5.0.2_Marked-up.pdf#page=4) и [спецификация Porsche 992](https://newsroom.porsche.com/en/2022/motorsports/porsche-911-gt3-r-generation-992-customer-racing-car-premiere-29201.html) для ACC.

## Происхождение параметров

**ACC.** Для большинства машин взяты справочные массы и ориентировочные мощности из [обзора Sim Racing Cockpit](https://simracingcockpit.gg/assetto-corsa-competizione-car-list/). Приоритет у спецификаций производителей в ссылках на Audi GT2, Porsche 718 и 992. Масса 992 взята из обзора. Для [Ford Mustang](https://coachdaveacademy.com/tutorials/tips-and-tricks-to-driving-acc-ford-mustang-gt3/) использованы данные Coach Dave Academy. Для BMW M6 и Bentley 2018 взята омологационная масса из [таблицы FIA 2018 года](https://www.acisport.it/public_federazione/2019/pdf/Agg_reg_-_File_da_allegare_non_presente_nel_sito_-_2017/2018-05-28_fia_bop_gt3.pdf#page=1). Масса Maserati GT2 взята из [таблицы SRO для Портимана](https://winter-series.racing/wp-content/uploads/2025-gtws-gt3-bop-portimaoii.pdf#page=4), мощность — у [производителя базового двигателя](https://www.maserati.com/global/en/corse/gt2/gt2-technical-specifications). У Nissan 2018 значение мощности из обзора приблизительное. [NISMO](https://www.nismo.co.jp/en/products/customerracing/pdf/nissan_gtr_nismo_gt3_2018-spec_en.pdf#page=12) указывает нижнюю границу мощности при 6500 об/мин.

**AC.** Массы и мощности соответствуют [сводке по автомобилям Kunos, раздел 3.6](https://github.com/munoznicolas/ac-license-center/blob/main/docs/03_kunos_official_resources_catalog.md). Это сторонняя выборка карточек машин. Данные не учитывают балласт отдельных серверов.

**iRacing.** Основной источник — раздел Tech Specs на странице 4 [руководств iRacing](https://www.iracing.com/resources/user-manuals/). Выбрана масса с пилотом и рабочими жидкостями. Для [McLaren 720S GT3 EVO](https://s100.iracing.com/wp-content/uploads/2024/09/Mclaren-720S-GT3_V2.pdf#page=4) используется руководство V2. Исключения перечислены ниже.

- BMW M4 GT3 EVO и Lamborghini Temerario GT3 используют мощность из карточек iRacing и минимальную массу без балласта из [таблицы DTM 2026](https://media.adac-motorsport.de/dl.php?dID=2614%2C2691%2C3600%2C3601&fID=99804#page=2).
- У Ford Mustang GT4 мощность указана [Ford Racing](https://www.fordracing.com/motorsport/sports-car-racing/mustang-gt4), минимальная масса — [SRO для S650](https://ffsagt.gt4series.com/documents/notice/1761/Balance%2Bof%2BPerformance%2B04%3A10%3A2024.pdf#page=2).
- Для исторических BMW Z4 и RUF Track использованы соответственно [данные BMW о версии FIA GT 2013](https://www.press.bmwgroup.com/brazil/article/detail/T0138623PT/bmw-sports-trophy-team-brasil-na-fia-gt-series?language=pt) и [карточка RUF в iRacing](https://www.iracing.com/cars/ruf-rt-12-r/).

**LMU.** Базовый срез — [баланс версии 1.5.0.2 для Бахрейна, страницы 2–4](https://lemansultimate.com/wp-content/uploads/2026/12/LMU_BOP_1.5.0.2_Marked-up.pdf#page=2). Для всех классов использована минимальная масса с пилотом. У Hypercar мощность соответствует первой ступени ограничения. Для LMGT3 таблица приводит проценты. Взяты номинальные мощности из карточек LMU без повторного масштабирования. Для Oreca 07 ELMS использована [мощность базового Gibson GK428](https://www.gibsontech.co.uk/engines/gk428-engine) в 450 кВт, что согласуется с [карточкой Oreca](https://lemansultimate.com/cars/oreca-07-gibson/) после округления.

## Обороты максимальной мощности

Ориентиры относятся к указанным версиям машины или базовым двигателям. Изменения баланса конкретного заезда могут сдвигать пик.

| Модель | об/мин | Источник |
| --- | ---: | --- |
| Porsche 718 Cayman GT4 Clubsport, ACC и iRacing | 7500 | [Porsche](https://newsroom.porsche.com/en/products/porsche-world-premiere-new-718-cayman-gt4-clubsport-16733.html) |
| Audi R8 LMS GT2 | 8000 | [Audi, стр. 7](https://uploads.audi-mediacenter.com/system/production/uploaded_files/16837/file/88af37eacb98dda553104ef3ab73e9b2350ca0bb/200114_BasisInfo_Audi_R8_LMS_GT2_2020_GB.pdf?1592303305=&disposition=attachment#page=7) |
| Ferrari 296, ACC и LMU | 7250 | [Спецификация GT3 2023](https://www.ultimatecarpage.com/spec/8284/Ferrari-296-GT3.html). Для ACC взяты также масса и мощность. |
| Porsche 911 GT3 R (991), ACC и AC | 7500 | [991.1](https://www.stuttcars.com/porsche-911-gt3-r-991-2016-2018/) и [991.2](https://www.stuttcars.com/porsche-911-gt3-r-991-2-2019-2020/) |
| Porsche 935 и 911 GT2 RS Clubsport Evo | 7000 | [935](https://www.stuttcars.com/2019-porsche-935/), [Clubsport](https://www.ultimatecarpage.com/spec/7467/Porsche-911-GT2-RS-Clubsport.html), [состав пакета Evo](https://newsroom.porsche.com/fr_CH/2023/motorsports/porsche-911-gt2-rs-clubsport-evo-kit-32087.html) |
| Maserati GT2 | 7500 | [Базовый двигатель Nettuno](https://www.maserati.com/us/en/news/nettuno-engine-mc20-reveal-9-september-modena) |
| BMW Z4 GT3, AC | 8300 | [Спецификация 515 bhp](https://www.scribd.com/doc/125662183/2011-BMW-Z4-GT3-Flyer) |
| BMW Z4 GT3, iRacing Legacy | 8600 | Спецификация BMW для версии FIA GT 2013 выше |
| Nissan GT-R Nismo GT3 (2018) | 6500 | Спецификация NISMO выше |
