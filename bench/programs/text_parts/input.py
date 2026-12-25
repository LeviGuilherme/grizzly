# How many rounds, how many lines, and a text of settings with comments, empty
# lines, spaces around the values and values in several languages.
VALUES = [
    "São Paulo, a maior cidade do Brasil, cheia de gente de todo lugar",
    "Praia de Pipa, areia, sol e mar",
    "東京,　大阪,　京都",
    "Привет, мир, как дела",
    "un café, deux croissants, trois pains au chocolat",
    "8080",
    "a small value with only a few words of plain text, and one more part",
    "a cidade de Ouro Preto, no estado de Minas Gerais, tem ladeiras de pedra",
]
LINES = 400
print(5000)
print(LINES)
for i in range(LINES):
    if i % 10 == 0:
        print(f"# group {i // 10}")
    elif i % 10 == 5:
        print()
    else:
        print(f"  name.of.setting.{i}  =   {VALUES[i % len(VALUES)]}  ")
