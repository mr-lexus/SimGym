## SimGym 0.5.0 beta 1

[Website](https://mr-lexus.github.io/SimGym/) · [Interactive drill](https://mr-lexus.github.io/SimGym/#training) · [Screenshots](https://mr-lexus.github.io/SimGym/#gallery) · [Руководство](https://github.com/mr-lexus/SimGym/blob/v0.5.0-beta.1/README.ru.md)

![A live brake-to-throttle attempt with simulated pedal input](https://raw.githubusercontent.com/mr-lexus/SimGym/v0.5.0-beta.1/docs/media/en/training.png)

### English

This first public beta brings offline pedal practice to Windows 10 and 11 x64. Start with **Universal → Braking threshold → Hit 60%**. You only need a brake axis for this exercise.

- Practise 49 variations across three difficulty levels and ten simulator profiles.
- Compare target curves, review individual phases and track accuracy across sessions.
- Train on DirectInput pedals or XInput triggers. A combined axis supports 45 variations. The four pedal-switch drills require independent axes.
- Choose English, Russian, Spanish, French or German.

**Downloads** · The x64 setup includes the offline WebView2 installer. Run `simgym.exe` directly if you already have WebView2. Both files are unsigned. Check their hashes against `SHA256SUMS.txt`.

**Hardware coverage** · The device probe detected a PXN VD4. Physical pedal travel has not been verified. Automated testing uses synthetic input. [Report an issue](https://github.com/mr-lexus/SimGym/issues) with your controller model and axis settings.

### Русский

Первая публичная бета тренажёра для Windows 10 и 11 x64. Занимайтесь без интернета и запущенного симулятора. Для старта выберите **«Универсальный → Порог торможения → Попадание в 60%»**. Достаточно одной оси тормоза.

- Доступны 49 вариантов упражнений, три уровня сложности и десять профилей.
- Сравнивайте графики, отрабатывайте отдельные фазы и отслеживайте точность по сессиям.
- Подключите педали DirectInput или геймпад XInput. На общей оси доступны 45 вариантов. Для четырёх вариантов смены педалей нужны две независимые оси.
- Интерфейс доступен на русском, английском, испанском, французском и немецком.

**Загрузка** · Установщик x64 включает WebView2. Если компонент уже есть на компьютере, запустите `simgym.exe` без установки. Оба файла без цифровой подписи. Контрольные суммы находятся в `SHA256SUMS.txt`.

**Проверка оборудования** · При диагностике программа обнаружила PXN VD4. Физическое нажатие педалей не проверялось. Автотесты используют синтетические данные. В [сообщении об ошибке](https://github.com/mr-lexus/SimGym/issues) укажите модель контроллера и настройки осей.

### SHA-256

```powershell
Get-FileHash .\SimGym_0.5.0_x64-setup.exe, .\simgym.exe -Algorithm SHA256
```
