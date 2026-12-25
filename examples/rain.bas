' A rain gauge with a reed contact, and the rain of the last 24 hours.
'$names: 'names.txt'
const contact = &hC1, tip = 28   ' hundredths of a millimetre for each tip
dim hour(23)
do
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
  time.pause 200
  fifths = fifths + 1
  if fifths = 5 then
    fifths = 0
    second = second + 1
    quiet = quiet + 1
    if quiet = 1800 and tips > 0 then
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
  total = 0 : most = 0
  for i = 0 to 23
    total = total + hour(i)
    if hour(i) > most then most = hour(i)
  next
  radio.send "hour", hour(now)
  radio.send "day", total
  radio.send "strongest", most
return
