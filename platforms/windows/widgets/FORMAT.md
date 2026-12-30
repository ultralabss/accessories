# Format of a widget

One JSON file. It only describes what is shown: there is no code in it, no address, no file name and no command, so a widget
made by anybody, also by an AI, cannot do more than show data the program gives it. The built-in widgets in `defs/` use
nothing else and are good examples.

```json
{
  "format": 1,
  "id": "my-memory",
  "name": {"en": "Memory", "sk": "Pamäť"},
  "note": "Used memory",
  "icon": "memory-stick",
  "click": "tasks",
  "switches": [{"key": "graph", "name": "Graph", "on": true}],
  "sizes": {
    "small": {
      "column": [
        {"text": "{system.ram|percent} %", "size": 36, "weight": 300},
        {"space": true},
        {"graph": "system.history.ram", "max": 1, "color": "orange", "height": 50, "when": "option.graph"}
      ]
    }
  }
}
```

`Def::parse` refuses anything it does not know and says where and why, for example `sizes.small.column[1]: unknown key "colour",
allowed are ...`, so whoever writes a widget can correct it from the message alone. Limits: 200 kB, 400 elements for each
size, nested 14 deep, 48 repetitions.

- `id`: `a-z`, `0-9` and `-`. `name`, `note` and every text: a text, or one for each language.
- `icon`: a name from `names.rs`.
- `click` (optional): `clock`, `weather`, `tasks`, `network`, `files`, `power`.
- `switches` (optional, at most 6): on or off in the menu of the widget, read as `option.<key>`.
- `sizes`: at least one of `small` (160 x 160), `medium` (336 x 160), `large` (336 x 336). 16 on each side stay free.

## Elements

Each has exactly one of these keys, and any of the common ones.

| Key | Value | More |
| --- | --- | --- |
| `row`, `column` | list of elements beside or below each other | `gap`; `each`, `skip`, `take` |
| `stack` | list of elements over each other | the same |
| `text` | text with values in braces | `size` 13, `weight` 500, `color`, `lines` 1 |
| `icon` | name of an icon, may be a value | `size` 18, `color` |
| `ring` | value 0 to 1 | `color`, `thick` 6, `inside`: an element |
| `bar` | value 0 to 1 | `from`: where it begins, `color`, `thick` 6 |
| `graph` | list of numbers, or up to four `{"values", "color"}` | `max`, `columns`: true for columns, `color` |
| `clock` | `true` | `seconds`: value, `numbers`: true |
| `space` | `true` | takes the room that is left |

Common: `grow` (share of the room left over), `width`, `height`, `pad` (number, or `[vertical, horizontal]`), `fill` (colour
behind it), `round`, `when` (shown only if this value is there and not 0), `align` (`left`, `center`, `right`), `valign`
(`top`, `center`, `bottom`).

`each` repeats the single element of a row, column or stack for every item of a list; inside, the item is `item`.

Colours: `primary`, `secondary`, `faint`, `track`, `accent`, `on-accent`, `blue`, `orange`, `aqua`, `yellow`, `magenta`, `green`,
`violet`, `red`, `#rrggbb`. The names change with dark and light glass, `#rrggbb` does not.

## Values

`path|filter:argument|...`, in texts inside braces. A number in the path picks from a list: `disks.list.0.free`.

| Source | Values |
| --- | --- |
| `clock` | `now` (for `time` and `date`), `hour`, `minute`, `second` |
| `weather` | `ready`, `note` (why not), `temp`, `icon`, `text`, `wind` km/h, `humidity`, `low`, `high`, `hours` [`name`, `icon`, `temp`, `rain`], `days` [`name`, `icon`, `low`, `high`, `from`, `to`] |
| `calendar` | `names` [`name`], `weeks` [`days` [`day`, `today`, `tone`, `busy`]], `events` [`title`, `when`], `note` |
| `system` | `cpu`, `gpu`, `ram`, `disk` (0 to 1), `cpu_temp`, `gpu_temp`, `ghz`, `ram_used`, `disk_free`, `down`, `up`, `peak`, `history` {`cpu`, `gpu`, `ram`, `down`, `up`} |
| `disks` | `list` [`letter`, `name`, `used`, `free`] |
| `battery` | `present`, `level`, `charging`, `tone`, `state`, `left` |

| Filter | |
| --- | --- |
| `round:1` | places after the point, 0 without a number |
| `percent` | 0.23 is 23 |
| `bytes`, `rate` | 3,2 MB and 3,2 MB/s |
| `time` | 9:05 |
| `date:dddd d. MMMM` | `d dd` day, `ddd dddd` weekday, `M MM MMM MMMM` month, `LLLL` month alone, `yyyy` |
| `upper` | |
| `or:text` | instead of nothing |
| `not`, `is:text`, `over:0.8` | for `when` |

## Widgets from others (not built yet)

The way for Claude or another AI is prepared, the entrance is not open: only the files in `defs/` are read. What is missing:

1. A folder `widgets` in `%APPDATA%\Ultra Accessories`, one file for each widget, and `Def::parse` on each.
2. A question before the first use: `Def::uses` lists the sources a widget reads, so the user is shown for example
   "reads your calendar" and decides. Nothing it shows can leave the computer, because it has nothing to send with.
3. A way in for the AI: a command that checks a file and returns the message of the parser, and one that draws a
   preview (`--shots` does that already).
4. New sources for data from the network would be a decision of their own: a fixed address the user approves, fetched by
   the program and never by the widget.
