## SimGym 0.6.0 beta 1

[Quick start](https://github.com/mr-lexus/SimGym/blob/v0.6.0-beta.1/README.md#inside-the-app) · [Старт с ходу](https://github.com/mr-lexus/SimGym/blob/v0.6.0-beta.1/README.ru.md#старт-с-ходу) · [Каталог автомобилей](https://github.com/mr-lexus/SimGym/blob/v0.6.0-beta.1/docs/rolling-cars.md) · [Расчёт скорости](https://github.com/mr-lexus/SimGym/blob/v0.6.0-beta.1/docs/rolling-physics.md)

![Two-pedal rolling start with simulated input in the ACC GT3 profile](https://raw.githubusercontent.com/mr-lexus/SimGym/v0.6.0-beta.1/docs/media/en/rolling.png)

### English

Open **Throttle → Rolling start**. Hold your speed with the throttle alone, or keep it fully pressed and control your speed with the brake. On green, floor the throttle or release the brake. The two-pedal technique requires independent axes.

- Choose from 112 car entries across nine game profiles. The Universal tab includes the full catalog.
- Set an average speed target, a strict limit or a symmetric range. Each tab remembers your car and start conditions.
- Review time in range, reaction time, pedal travel time and speed gain. Compare attempts under matching conditions in Progress.

SimGym estimates speed from your pedal input. The training model has yet to be verified against in-game telemetry.

**Windows 10 / 11 x64** · The installer includes WebView2. If you already have WebView2, you can run `simgym.exe` directly. Both files are unsigned. Compare the output of the command below with `SHA256SUMS.txt`.

### Русский

Откройте **«Газ → Старт с ходу»**. Удерживайте скорость газом или нажмите газ до упора и регулируйте скорость тормозом. На зелёный нажмите газ до упора или отпустите тормоз. Для старта с двух педалей нужны независимые оси.

- Выбирайте из 112 версий автомобилей в девяти игровых профилях. Весь каталог доступен на вкладке «Универсальный».
- Задайте правило по средней скорости, строгий лимит или симметричный допуск. Каждая вкладка запоминает автомобиль и условия старта.
- В отчёте смотрите время в диапазоне, время реакции, время перемещения педали и прирост скорости. В разделе «Прогресс» можно сравнить попытки в одинаковых условиях.

SimGym рассчитывает скорость по положению педалей. Тренировочную модель ещё не сверяли с телеметрией игр.

**Windows 10 / 11 x64** · Установщик включает WebView2. Если компонент уже установлен, можно сразу запустить `simgym.exe`. Оба файла без цифровой подписи. Сверьте результат команды с `SHA256SUMS.txt`.

### SHA-256

```powershell
Get-FileHash .\SimGym_0.6.0_x64-setup.exe, .\simgym.exe -Algorithm SHA256
```
