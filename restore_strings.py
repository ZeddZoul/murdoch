#!/usr/bin/env python3
"""
Fix broken string literals caused by aggressive comment removal.
The issue: strings like "should work" got broken into "should work" (missing closing quote).
"""
import re
from pathlib import Path

def fix_broken_strings(content):
    """Fix strings that lost their closing quotes."""
    lines = content.split('\n')
    fixed_lines = []
    
    for line in lines:
        if '");' in line or '")' in line:
            open_quotes = line.count('"')
            if open_quotes % 2 != 0:
                line = line.replace('");', ' ");').replace('")', ' ")')
        fixed_lines.append(line)
    
    return '\n'.join(fixed_lines)

for rs_file in Path('src').rglob('*.rs'):
    if rs_file.name == 'analyzer.rs':
        continue
    
    try:
        content = rs_file.read_text()
        fixed = fix_broken_strings(content)
        rs_file.write_text(fixed)
        print(f"Fixed {rs_file}")
    except Exception as e:
        print(f"Error fixing {rs_file}: {e}")

print("\nDone!")
