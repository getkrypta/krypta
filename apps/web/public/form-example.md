---
language: en
layout: classic
dark-mode: yes
theme: ocean
accent: #224466
background: #e8f0f7
header-font: Fraunces
question-font: Inter
text-font: Lora
header-size: 30
question-size: 16
text-size: 16
header-style: 700
question-style: 500
text-style: italic
confirmation: Thanks for your feedback!
confirmation: We read every answer.
one-response: yes
edit-responses: yes
accepting: yes
notify: yes
closes: 2030-12-31 17:00
max-responses: 200
quiz: yes
---

# Event feedback

Tell us how it went.
It takes two minutes.

## Your name *
type: short text

## Your email address
type: email

## How was the event? *
id: rating
type: rating
style: stars
max: 5

## What went wrong?
> Tell us as much as you like.
> We read every answer.
type: long text
show-if: rating at most 2

## How likely are you to recommend it?
id: recommend
type: rating
style: scale
min: 0
max: 10
min-label: Not at all
max-label: Definitely

## Would you return?
id: return
type: multiple choice
- Yes
- Maybe
- No
other: yes

## What convinced you?
type: long text
show-if: return is Yes

## Which sessions did you attend?
type: checkboxes
- [ ] Opening talk
- [ ] Workshop
- [ ] Panel
other: no

## Which day suited you best?
type: dropdown
- Friday
- Saturday
- Sunday

## When did you arrive?
type: date

## How many people came with you?
type: number

## Add a photo from the day
type: file

# Quick quiz

## Which of these are prime?
type: checkboxes
- [x] 2
- [x] 3
- [ ] 4
points: 3

## Capital of France?
type: short text
answer: Paris
answer: paris, france
points: 2

---

## How many days did the event run?
type: number
answer: 3
points: 1

## Which city hosted the event?
type: dropdown
- Lisbon
- Madrid
- Rome
answer: Lisbon
points: 2

## Which colour is the event badge?
type: multiple choice
- Blue
- Green
answer: Blue
