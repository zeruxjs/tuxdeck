"""Compile sparse TuxDeck translations for GTK and GNOME Shell."""
import json
import re
import sys
from pathlib import Path

root = Path(__file__).resolve().parents[1]
directory = root / 'locales'


def unique(pairs):
    result = {}
    for key, value in pairs:
        if key in result:
            raise ValueError(f'Duplicate translation: {key}')
        result[key] = value
    return result


def read(path):
    return json.loads(path.read_text(encoding='utf-8'), object_pairs_hook=unique)


def quote(text):
    if not isinstance(text, str) or any(ord(c) < 32 for c in text):
        raise ValueError(f'Expected a single line of text: {text!r}')
    return json.dumps(text, ensure_ascii=False)


def compile_catalogs():
    english = read(directory / 'en.json')
    catalogs = {}
    for path in sorted(directory.glob('*.json')):
        code = path.stem
        if code == 'en':
            continue
        if not re.fullmatch(r'[a-zA-Z]{2,8}(?:-[a-zA-Z0-9]{1,8})*', code):
            raise ValueError(f'Invalid language tag: {code}')
        strings = read(path)
        name = strings.pop('_name')
        if not name.strip():
            raise ValueError(f'Empty language name: {code}')
        quote(name)
        translated = {}
        for key, value in strings.items():
            if key not in english or key == '_name':
                raise ValueError(f'{code}: unknown English string {key!r}')
            quote(value)
            if value.strip() and value.strip() != key:
                translated[key] = value.strip()
        if translated:
            catalogs[code] = (name, translated)
    return catalogs


def generate():
    catalogs = compile_catalogs()
    if sys.argv[1] == 'shell':
        source = (root / 'packaging/gnome/extension.js').read_text()
        values = {code: {key: v for key, v in strings.items() if quote(key) in source}
                  for code, (_, strings) in catalogs.items()}
        print('const translations = ' + json.dumps({k:v for k,v in values.items() if v},
              ensure_ascii=False, separators=(',', ':')) + ';')
        return
    print('&[("en","English",&[]),')
    for code, (name, strings) in catalogs.items():
        print(f'({quote(code)},{quote(name)},&[')
        for key, text in sorted(strings.items()):
            print(f'({quote(key)},{quote(text)}),')
        print(']),')
    print(']')


if __name__ == '__main__':
    generate()
