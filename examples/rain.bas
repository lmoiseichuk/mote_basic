' mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
'
' A rain gauge: a small bucket tips over whenever it is full, and closes a reed contact.
'
' It reports when rain begins and when it is over. Every hour it reports the rain of this hour, of the last 24 hours, and
' of the strongest hour among them. All amounts are in hundredths of a millimetre.
'
' Try it: tools/linux64/mote run examples/rain.bas pin.read.C1=1,1,1,1,1,1,1,0,0,0 --seconds 3700

'$names: 'names.txt'
const contact = &hC1            ' to ground: 0 while it is closed
const tip = 28                  ' the rain that fills the bucket once
const dry.time = 1800           ' after so many seconds without a tip the rain is over

dim hour(23)

do
  ' A contact opens and closes several times within a few milliseconds, so a change counts if it is still there later.
  level = pin.read(contact)
  if level <> before then
    time.pause 20
    if pin.read(contact) = level then
      before = level
      if level = 0 then
        hour(now) = hour(now) + tip
        tips = tips + 1
        if tips = 1 then radio.send "rain begins", 1
        quiet = 0
      end if
    end if
  end if

  ' Five of these pauses are a second.
  time.pause 200
  fifths = fifths + 1
  if fifths = 5 then
    fifths = 0
    second = second + 1
    quiet = quiet + 1
    if quiet = dry.time and tips > 0 then
      radio.send "rain over", tips * tip
      tips = 0
    end if
  end if

  if second = 3600 then
    second = 0
    gosub report
    now = (now + 1) mod 24
    hour(now) = 0
  end if
loop

report:
  total = 0
  most = 0
  for i = 0 to 23
    total = total + hour(i)
    if hour(i) > most then most = hour(i)
  next
  radio.send "hour", hour(now)
  radio.send "day", total
  radio.send "strongest", most
return
