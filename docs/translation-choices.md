# Translation choices

Every translation has to decide things that have no neutral answer. This
page lists the decisions of the PRIME GIRL translation, says who made each
one, and, where a choice is hard to judge without the original, quotes a
short Japanese passage next to its English. The quotations are kept short
and none comes from an adult scene. The full list of names and recurring
terms, in Japanese and English, is [../translation/glossary.tsv](../translation/glossary.tsv).

"The author" is the person who runs this project; "default" means a choice
set by the working sessions and open to revision by the author.

## General

| Choice | Decided by |
|---|---|
| English, American spelling and usage ("apartment", "cell phone") | the author (English by default for every project) |
| Japanese suffixes kept: -san, -kun, -chan, -sama, and "senpai" / "kohai" | the author (suffixes, "kohai"); default ("senpai", "-sama") |
| Names without macrons: Ryo, Gamo, Chusuke, Yusaku | the author, following the romanisation printed on the game's own images |
| Given name first, family name second (Kiriko Nanase) | default, like the game's own introduction cards |
| Adult scenes translated as written: nothing added, nothing toned down | the author |
| Plain ASCII typography: straight quotes, `...`, no accents, no dashes | default (and safe for the engine's code page) |
| Japanese laughs kept as they are written: "Fufu", "Ufufu" | the author |

## Suffixes carry the relationships

Who calls whom by which name and suffix is part of the story: Takuya keeps
calling Kiriko "Nanase-san" long after the others have dropped formality,
Ryo tells him on the first evening to drop the "-san", and a friendship can
start the moment two men stop speaking politely. Rendering the suffixes
away would erase those moments, so they stay.

> 楽しかったよ、七瀬さん。 (`01a15_00060`)
> "This was fun, Nanase-san."

## Polite and plain speech

Japanese marks politeness in the verb; English has to do it with the shape
of the sentence. When a line is polite (between strangers, or towards
someone older), the English stays in full sentences, without slang or
clipped forms; it only relaxes when the Japanese does, because that change
is often noticed by another character. The first line of the game, Takuya
approaching a stranger, sets the tone:

> 良かったら、話しませんか？ (`007dc_00001`)
> "If you don't mind... would you like to talk?"

Kiriko never leaves the polite register with Takuya: no "right?", "I bet",
"Sure."; she says "isn't it?" and "Yes" rather than "Okay".

## One phrase, several situations

The set phrase said at the end of a working day (*otsukaresama deshita*,
about 117 times in the game) has no single English equivalent. It gets one
form per situation:

| Situation | English | Decided by |
|---|---|---|
| leaving the office (the Boss, Gamo-san, Takuya) | "Good work today" | default |
| said by Kiriko, to Takuya or anyone older | "Thank you for your hard work today" | the author |
| raising glasses | "Cheers!" | the author |
| at the bar or in the street in the evening | an ordinary greeting ("Good evening", "Thank you for tonight") | default |
| to someone leaving for work | "Take care" | default |

> お疲れさまでした～！ (`58afb_04571`, everyone at the office)
> "Good work todaaay!"
>
> あ…お疲れさまでした。 (`9bb89_08033`, Kiriko)
> "Oh... thank you for your hard work today."

## Keywords inside sentences

Many choices are made by clicking a keyword (shown in cyan) inside a line.
The English must keep **the same number of keywords**, each one a phrase
that still makes sense as the thing you choose to ask about; the order may
change with English word order. `pg_texte.py controler` refuses a line
whose keyword count differs.

> \<どんなお仕事\>をなさっているんですか？ 私は\<まだ学生\>で…社会のことにうとくて。 (`00985_00007`)
> "\<What kind of work\> do you do? I'm \<still a student\>... so I don't know much about the working world."

Menus all start with the same line, Takuya's thought "(What should I
do...?)" (`（どうする…？）`), checked against the glossary; options are at
most 40 displayed characters and end with punctuation.

## Names

| Japanese | English | How it was settled |
|---|---|---|
| 社長 (the head of Takuya's firm) | Boss | the author; reserving "Boss" for her alone (other superiors are "supervisor" or "manager") is a default |
| ｍａｙａ (the bar) | `"maya"`, in quotes and lower case | the author, so that the bar is never confused with Maya-san |
| 綾霞音 (the city) | Ayakane | the author, from a voice line where the name is spoken |
| the author Saori quotes, a street, a hot-spring town | Jiro Kunosaka, Hiiragi Street, Shirouchi Hot Springs | the author, by ear from the voices; the kanji alone allow several readings |
| Maya-san's given name | Kyoko | the author, by ear from a voice line |
| 周船寺 (Saori's family name) | Susenji | the reading the game itself gives in one line |

Unnamed characters keep descriptive names ("Woman on the Left", "Clerk"),
because the game shows them that way until they introduce themselves.

## Recurring terms

| Term | English | Decided by |
|---|---|---|
| the business the plot of two batches turns on (*fuzoku*) | "the sex trade" (never "sex clubs" or "adult entertainment") | the author |
| office workers | "salaryman" for the men, "office worker" for the women (*OL*) | the author |
| the long-sleeved New Year kimono | "furisode", kept in Japanese | the author |
| *suki* / *aishiteru* in a declaration | "I love you" / "I'm in love with you" | default, after review |
| the game's own title in dialogue | "Prime Girl" | default |

## Small things that add up

- Sighs and interjections are translated by their meaning (relief,
  weariness, satisfaction), not by one word; "Phew" only for real relief.
- Two dots or more of Japanese ellipsis become `......`, one becomes
  `...`; never `?...` (`What? ...Really?`).
- Long vowels are doubled letters ("Whaaat!?"), never a tilde.
- No capitals for emphasis; emphasis goes into the wording.
- When the Japanese does not say whether a person is a man or a woman, the
  translator looks for the answer elsewhere in the game; if the game never
  says, the English stays neutral.
- When an option repeats a word from the line before it, or the reply
  repeats the option, the English repeats the same word.

## Width

The original engine never wraps text. The English is laid out in two ways
(see [translation-patch.md](translation-patch.md#5-width-of-the-text)): by
default the engine wraps it by words in a proportional font (Arimo Bold,
the author's choice after comparing screenshots); for the fixed-width font
that imitates the original, a second script is pre-wrapped at 40
characters per line, three lines per page.
