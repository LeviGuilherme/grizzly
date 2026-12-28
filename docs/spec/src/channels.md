# Channels

r[channel.type]
A `Channel<T, N>` is a queue of at most `N` values of the type `T`, which starts empty with `{}`. `N` shall be one or more (`E0201`).
@ 26: etapa-7/pass/p15 etapa-7/fail/f21

r[channel.stays]
A channel is never copied (`E0503`), and shall not move while one of its ends exists (`E0501`).
@ 26: etapa-7/fail/f19 etapa-7/fail/f20

## Ends

r[channel.ends]
`sender()` makes an end that sends, a `Sender<T>`, and `receiver()` one that receives, a `Receiver<T>`. There may be any number of each. The type of an end does not have the capacity of the channel.
@ 25, 26: etapa-7/pass/p15

r[channel.one-receiver]
Each value sent reaches exactly one receiver.
@ 26: etapa-7/pass/p15 etapa-7/pass/p16

r[channel.order]
The values that one sender sends are received in the order they were sent. The order between the values of different senders is not specified.
@ 25: etapa-7/pass/p15 etapa-7/pass/p19

r[channel.closed]
A channel is over for who receives when it had a sender, none is left and the queue is empty. It is over for who sends when it had a receiver and none is left. Nothing in a program closes a channel: an end ceases to exist by its `Drop`.
@ 25, 26: etapa-7/pass/p15 etapa-7/pass/p17

r[channel.not-started]
Before the first sender is made, who receives waits; before the first receiver is made, who sends waits only when there is no room.
@ 26: etapa-7/pass/p45

## Sending and receiving

r[channel.send]
`send(value)` puts the value in the channel, and waits while it is full. It gives `true`, or `false` when nobody will receive any more.
@ 25, 26: etapa-7/pass/p15 etapa-7/pass/p16

r[channel.try-send]
`try_send(value)` does not wait. It gives `none` when the value was sent, and the value itself when it was not.
@ 26: etapa-7/pass/p15 etapa-7/pass/p16

r[channel.receive]
`receive()` takes the oldest value, and waits while there is none. It gives `none` when the channel is over.
@ 25, 26: etapa-7/pass/p15

r[channel.try-receive]
`try_receive()` does not wait. It gives `none` when there is no value now.
@ 26: etapa-7/pass/p15

r[channel.iterate]
A `Receiver` is an iterator: a `for` over it receives each value until the channel is over.
@ 25: etapa-7/pass/p15

## What is sent

r[channel.owner]
A value sent belongs to the channel until it is received, and then to who received it. A `send` that gives `false` ends the value in the call.
@ 26: etapa-7/pass/p16

r[channel.drop]
The values that are still in a channel when it ceases to exist end with it, each with its `drop`.
@ 26: etapa-7/pass/p16

r[channel.references]
The references inside a value that is sent shall refer only to what outlives the channel (`E0504`).
@ 26: etapa-7/fail/f14 etapa-7/pass/p14

r[channel.references.lent]
What those references refer to is lent while the channel exists, and while what was received is used: it shall not change until then (`E0501`).
@ 26: etapa-7/fail/f15 etapa-7/fail/f16
