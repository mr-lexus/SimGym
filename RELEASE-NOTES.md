## SimGym 0.5.1 beta 1

[Compare the brake targets](https://mr-lexus.github.io/SimGym/#profiles) · [Try the drill](https://mr-lexus.github.io/SimGym/#training) · [Сравнить цели](https://mr-lexus.github.io/SimGym/ru/#profiles) · [Руководство](https://github.com/mr-lexus/SimGym/blob/v0.5.1-beta.1/README.ru.md#профили-для-сухой-трассы)

![Brake to throttle in ACC GT3 and iRacing GT3](https://raw.githubusercontent.com/mr-lexus/SimGym/v0.5.1-beta.1/docs/media/en/compare.png)

### English

**Which number should you aim for?** Follow the peak shown beside the drill. In **Brake to throttle**, ACC GT3 targets **65%** and iRacing GT3 targets **45.5%**. Each uses 65% of its profile maximum.

- Open **About profile** for the maximum and a link to the driving technique behind the profile. Your pedal still has its full calibrated range.
- The LMU Hypercar and LMP2 ELMS panels no longer show a release step from archived steering exercises.
- The website now shows the drill peak alongside the profile maximum in all five languages.
- Target curves, scoring, calibration and session history are unchanged.

**Windows 10 / 11 x64** · The installer includes WebView2. You can run `simgym.exe` directly if WebView2 is already installed. Both files are unsigned. Compare the hashes below with `SHA256SUMS.txt`.

### Русский

**На какое число ориентироваться?** Следите за пиком тормоза рядом с упражнением. В задании **«С тормоза на газ»** для ACC GT3 нужно набрать **65%**, а для iRacing GT3 — **45,5%**. В обоих случаях это 65% от максимума профиля.

- В разделе **«О профиле»** указаны максимум и источник по технике пилотирования. Весь откалиброванный диапазон педали остаётся доступным.
- В профилях LMU Hypercar и LMP2 ELMS убрали подсказку о сбросе на прямой из архивных упражнений с рулём.
- Сайт показывает пик упражнения и максимум профиля на пяти языках.
- Кривые, оценка попыток, калибровка и история занятий остались прежними.

**Windows 10 / 11 x64** · Установщик включает WebView2. Если компонент уже установлен, можно сразу запустить `simgym.exe`. Оба файла без цифровой подписи. Сверьте результат команды с `SHA256SUMS.txt`.

### SHA-256

```powershell
Get-FileHash .\SimGym_0.5.1_x64-setup.exe, .\simgym.exe -Algorithm SHA256
```
