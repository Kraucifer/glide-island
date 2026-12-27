# Glide Island: конфиденциальность

**Коротко: я, автор мода, не получаю о вас никаких данных и они мне не нужны.**
В моде нет телеметрии, аналитики и аккаунтов, у него нет своих серверов. Я делаю его просто потому, что мне так хочется.
Мод бесплатный, в нём нет рекламы, и он ничего не продаёт.

## Где хранятся данные

Настройки, дела, хранилище скопированного, последний заряд устройств и время в играх хранятся в папке `%LOCALAPPDATA%\Smooth` на вашем компьютере.
Если удалить эту папку, данных не останется.

## Что программа читает на компьютере

Всё перечисленное остаётся на компьютере и никуда не отправляется:

- закреплённые программы из «Пуска» Windows;
- файл `~/.claude.json`, чтобы показать лимиты Claude, если они включены;
- логи Razer Synapse и HID-устройства, чтобы показать заряд мыши, наушников и клавиатуры;
- файлы лаунчеров (Steam, Epic, Xbox, GOG, EA, Ubisoft, Battle.net, Riot, Rockstar), чтобы показать установленные игры и их обложки;
- список запущенных процессов для окна «Ресурсы»;
- уведомления и буфер обмена. Это функции оригинала, они описаны в его [README](README.md#privacy).

## Когда программа выходит в сеть

Программа обращается только к сторонним сервисам и только ради функций, которые вы включили:

| Функция | Куда | Что уходит |
|---|---|---|
| Проверка новых версий | GitHub, репозиторий оригинала | Ничего о вас. GitHub видит только адрес и название программы. В моде эту проверку лучше выключить: обновление поставит официальную версию вместо мода |
| Погода | [Open-Meteo](https://open-meteo.com) | Название города, пока вы его ищете, затем координаты |
| Качество воздуха | [IQAir](https://www.iqair.com) | Ваш ключ IQAir и координаты города (до трёх знаков после запятой) |
| Подключение ключа и карта станций IQAir | Сайт IQAir во встроенном окне в режиме InPrivate | Вход на сайт идёт напрямую в IQAir. Мод не читает и не хранит пароли, временная папка окна удаляется после закрытия. После нажатия кнопки программа до 15 минут проверяет буфер обмена и ждёт, когда вы скопируете ключ. Всё остальное, что вы копируете, она пропускает |
| Активность GitHub | GitHub | Имя пользователя, которое вы ввели |
| Календари | Адреса `.ics`, которые вы добавили | Обычный запрос по этим адресам |
| Лимиты ИИ | Адреса `https://`, которые вы добавили | Обычный запрос по этим адресам |
| Поиск в интернете | Выбранный поисковик | Запрос открывается в вашем браузере |

## Что программа меняет в системе

- Как и оригинал, программа заменяет панель задач. Команда `smooth.exe --quit` возвращает всё как было.
- При встряхивании мыши программа на время увеличивает системный курсор или показывает лупу, а затем возвращает курсор к обычному.
- Очистка удаляет только то, что вы отметили.
  Временные файлы удаляются только если они старше недели. Куки и корзина по умолчанию выключены, и перед их очисткой программа спрашивает дважды.
- «Снять задачу» никогда не закрывает программы из папки Windows и сам Smooth.

## Связь

С вопросами о моде пишите Kraucifer на GitHub. Вопросы о самой программе Smooth лучше задавать её автору, [fursonek](https://github.com/fursonek/smooth).

---

# Glide Island: privacy (English)

**In short: I, the author of this mod, receive no data about you, and I do not want any.**
The mod has no telemetry, no analytics and no accounts, and it has no servers of its own. I make it simply because I want to.
It is free, has no ads, and sells nothing.

All settings and data stay in `%LOCALAPPDATA%\Smooth` on your computer. The program reads some things on your computer:

- Windows Start pins;
- `~/.claude.json`, for Claude limits;
- Razer Synapse logs and HID devices, for battery levels;
- game launcher files;
- the process list.

None of this is sent anywhere.

The program contacts third-party services only for features you turn on:

- GitHub, for update checks. Turn this off in the mod, or an update will replace it with the official version.
- Open-Meteo, for weather: the town name, then its coordinates.
- IQAir, for air quality: your key and the town's coordinates. The key setup window and the station map open InPrivate and never read or store passwords.
- GitHub activity, for the user name you enter.
- Calendar `.ics` addresses and AI-limit addresses that you add.
- The search engine you choose, opened in your browser.

Questions about the mod: Kraucifer on GitHub. Questions about Smooth itself: its author, [fursonek](https://github.com/fursonek/smooth).
