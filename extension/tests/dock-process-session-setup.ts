// The session under test with a fake clock, a fake wire and a recording
// log; its ready pushes a close, so the state flowing after the hello shows.

import {Session} from '../src/dock/session.js';
import type {ProgramMessage} from '../src/dock/protocol-program.js';
import {FakeClock, FakeWire, recordingLog} from './dock-process-host-fakes.js';

export function setup(auto = true) {
    const clock = new FakeClock();
    const wire = new FakeWire(auto);
    const {log, lines} = recordingLog();
    const messages: ProgramMessage[] = [];
    let readies = 0;
    let session: Session;
    const events = {
        ready: () => {
            readies++;
            session.push({type: 'close'});
        },
        message: (m: ProgramMessage) => messages.push(m),
    };
    session = new Session(wire, clock, events, log);
    return {clock, wire, lines, messages, session, readies: () => readies};
}
