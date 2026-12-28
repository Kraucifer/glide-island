"""A sheet of small stills: python film/tour/contact.py out.jpg still.jpg…"""
import sys
from PIL import Image
pics = [Image.open(p).resize((960, 540), Image.LANCZOS) for p in sys.argv[2:]]
sheet = Image.new("RGB", (1930, (len(pics) + 1) // 2 * 550))
for i, p in enumerate(pics):
    sheet.paste(p, (i % 2 * 970, i // 2 * 550))
sheet.save(sys.argv[1], quality=88)
