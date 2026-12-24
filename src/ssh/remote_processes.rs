// SPDX-License-Identifier: MIT OR Apache-2.0
// Pure module — no `unsafe`, no network.
#![forbid(unsafe_code)]
//! Reads a process listing of the server and picks the processes of one command.
//!
//! The choice goes by parentage, never by command text. The chain must start at the
//! `sshd` that serves this very connection, seen alive in the same listing. Without
//! that proof no process is chosen.

use std::collections::{HashMap, HashSet};

use crate::ssh::packing::{escape_shell_single_quotes, Elevation, PackedCommand};

/// Marks the start of the listing. Login scripts may print before it, and the
/// output of a forced command does not have it at all.
const LISTING_MARK: &str = "ssh-cli-processes ";

/// Follows the number of the shell when the listing has the session of each process.
const SESSION_MARK: &str = "sid";

/// Follows [`SESSION_MARK`] when the listing also has the real user of each process.
const USER_MARK: &str = "ruid";

/// Number of root, the same on every Unix.
const ROOT_USER: u32 = 0;

/// Prints one process per line, in the order [`Entry`] reads. Goes last on the line,
/// after the option that selects the processes.
///
/// The session comes before the state, which `BusyBox` may print as two words.
const LISTING_FIELDS: &str = "-o pid= -o ppid= -o pgid= -o sid= -o ruid= -o stat= -o comm=";

/// The same without the real user, for a `ps` that does not know it.
const FIELDS_WITHOUT_USER: &str = "-o pid= -o ppid= -o pgid= -o sid= -o stat= -o comm=";

/// Without the session either, for a `ps` that does not know it, as on macOS.
const FIELDS_WITHOUT_SESSION: &str = "-o pid= -o ppid= -o pgid= -o stat= -o comm=";

/// Command that lists the processes in `selection`, an option of `ps`.
///
/// `-A` can take seconds on a busy server; asking about given numbers is quick.
pub(crate) fn listing_command(selection: &str) -> PackedCommand {
    // `$$` is the shell that runs the listing, which leads to this connection. All but the
    // last listing are held back until `ps` accepts them, because some print a part before
    // they fail. `printf` leaves a backslash in a name alone, and `echo` may not.
    let script = format!(
        "if l=$(ps {selection} {LISTING_FIELDS} 2>/dev/null); \
         then echo {LISTING_MARK}$$ {SESSION_MARK} {USER_MARK}; printf \"%s\\n\" \"$l\"; \
         elif l=$(ps {selection} {FIELDS_WITHOUT_USER} 2>/dev/null); \
         then echo {LISTING_MARK}$$ {SESSION_MARK}; printf \"%s\\n\" \"$l\"; \
         else echo {LISTING_MARK}$$; ps {selection} {FIELDS_WITHOUT_SESSION}; fi"
    );
    Elevation::None.pack(&format!("sh -c {}", escape_shell_single_quotes(&script)))
}

/// Drops `sudo` and `su` from `targets`: both pass a signal on to the command they
/// run, which would then get it twice. They leave when that command does.
pub(crate) fn once_per_process(targets: &[Process]) -> Vec<Process> {
    let direct: Vec<Process> = targets.iter().filter(|p| !p.elevates()).cloned().collect();
    if direct.is_empty() {
        targets.to_vec()
    } else {
        direct
    }
}

/// One live process of the server.
///
/// Number, group and name together tell it apart from a later process that was
/// given the same number.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Process {
    pub(crate) pid: u32,
    pub(crate) group: u32,
    /// `None` when the server does not tell it.
    session: Option<u32>,
    name: String,
}

impl Process {
    /// Program name; some systems list the whole path.
    fn program(&self) -> &str {
        self.name.rsplit('/').next().unwrap_or_default()
    }

    fn elevates(&self) -> bool {
        matches!(self.program(), "sudo" | "su")
    }
}

/// One line of the listing.
struct Entry {
    process: Process,
    parent: u32,
    /// Real user, when the server tells it. Not in [`Process`], because a process that
    /// changes it is still the same one.
    user: Option<u32>,
    /// Already dead, waiting for its parent to collect it.
    zombie: bool,
    /// Leads a session, as after `setsid`.
    leads_session: bool,
}

impl Entry {
    /// Reads `pid ppid pgid [sid [ruid]] stat comm`; the name may be empty or contain
    /// spaces.
    fn parse(line: &str, with_session: bool, with_user: bool) -> Option<Self> {
        let mut fields = line.split_whitespace();
        let pid = fields.next()?.parse().ok()?;
        let parent = fields.next()?.parse().ok()?;
        let group = fields.next()?.parse().ok()?;
        let session = if with_session {
            Some(fields.next()?.parse().ok()?)
        } else {
            None
        };
        // An odd number only leaves the user unknown; the line is still good.
        let user = if with_user {
            fields.next()?.parse().ok()
        } else {
            None
        };
        // The state is an uppercase letter; the flags follow, `s` for a session leader.
        // BusyBox does not print that flag.
        let stat = fields.next()?;
        let name = fields.collect::<Vec<_>>().join(" ");
        Some(Self {
            process: Process {
                pid,
                group,
                session,
                name,
            },
            parent,
            user,
            zombie: stat.starts_with('Z'),
            leads_session: session.map_or(stat.contains('s'), |leader| leader == pid),
        })
    }
}

/// `entry`, its parent and so on, up to the server process of the connection.
fn lineage<'a>(
    by_pid: &'a HashMap<u32, &'a Entry>,
    entry: &'a Entry,
    server: u32,
) -> impl Iterator<Item = &'a Entry> {
    // Bounded by the listing itself, in case the parents form a loop.
    std::iter::successors(Some(entry), move |e| by_pid.get(&e.parent).copied())
        .take(by_pid.len())
        .take_while(move |e| e.process.pid != server)
}

/// The processes of the command, as one listing shows them.
pub(crate) struct Family {
    /// Those alive, sorted by number.
    pub(crate) processes: Vec<Process>,
    /// Live processes that the command set free: descendants that `setsid` moved to a
    /// session of their own, and those that lost their parent and have a group of their
    /// own in a session of the command. They are not ended, and as long as one lives the
    /// command has not ended either.
    pub(crate) detached: Vec<Process>,
    /// The server hides processes from the login user, so nobody left in sight does
    /// not mean that nobody is left.
    pub(crate) partial: bool,
    /// Groups led by a process that the server started: a channel signal goes to them.
    pub(crate) signalled_groups: HashSet<u32>,
    /// Whether `sudo` or `su` already accepted the password and started something.
    /// `None` when neither is there to tell.
    pub(crate) elevation_passed: Option<bool>,
}

/// The processes that one listing asked for, at one moment.
pub(crate) struct Snapshot {
    /// The shell that made the listing.
    own: u32,
    entries: Vec<Entry>,
}

impl Snapshot {
    /// `None` when any part is not what the listing prints, as in the output of a
    /// forced command.
    pub(crate) fn parse(text: &str) -> Option<Self> {
        let (_, listing) = text.split_once(LISTING_MARK)?;
        let mut lines = listing.lines();
        let mut header = lines.next()?.split_whitespace();
        let own = header.next()?.parse().ok()?;
        let with_session = header.next() == Some(SESSION_MARK);
        let with_user = header.next() == Some(USER_MARK);
        let entries = lines
            .filter(|line| !line.trim().is_empty())
            .map(|line| Entry::parse(line, with_session, with_user))
            .collect::<Option<Vec<_>>>()?;
        Some(Self { own, entries })
    }

    /// Those of `known` that are still alive. The name is not compared, because a
    /// process may replace its program.
    pub(crate) fn alive(&self, known: &[Process]) -> Vec<Process> {
        let is_alive = |known: &&Process| {
            self.entries
                .iter()
                .any(|e| !e.zombie && e.process.pid == known.pid && e.process.group == known.group)
        };
        known.iter().filter(is_alive).cloned().collect()
    }

    /// Whether the groups of `processes` still have a member. A detached program may
    /// hand its work over to a child and leave.
    pub(crate) fn has_group_of(&self, processes: &[Process]) -> bool {
        self.entries
            .iter()
            .any(|e| !e.zombie && processes.iter().any(|p| p.group == e.process.group))
    }

    /// Live processes that belong to the command. Needs a listing of every process of
    /// the server.
    ///
    /// The server process of this connection is the parent of the session that made
    /// the listing. Its other children lead the sessions of the command, and every
    /// process in their groups belongs to it. So does every process in a group that
    /// had one of the `known`, which covers those whose leader is gone, even when they
    /// started after the previous listing.
    ///
    /// Their descendants belong to it too, because programs such as `timeout` start a
    /// group of their own. Without elevation the search stops at a process that leads
    /// another session: the user detached it on purpose, with all it started. When
    /// `elevated` it goes on, because the monitor of `sudo` and the `su` of some systems
    /// start such a session by themselves.
    ///
    /// `None` when the parent is not an `sshd`: nothing can be concluded then.
    pub(crate) fn family(&self, known: &[Process], elevated: bool) -> Option<Family> {
        let by_pid: HashMap<u32, &Entry> =
            self.entries.iter().map(|e| (e.process.pid, e)).collect();
        // The same number twice means that a process name with a line break forged a
        // line. The numbers may go to a `kill` that runs as root.
        if by_pid.len() != self.entries.len() {
            return None;
        }
        let own_group = by_pid.get(&self.own)?.process.group;
        let server = by_pid.get(&own_group)?.parent;
        let server_entry = by_pid.get(&server)?;
        if !server_entry.process.name.contains("sshd") {
            return None;
        }
        // In a usual login that parent belongs to root, so it is the first to vanish
        // when the system hides the processes of others. Zero is a parent outside the
        // container, which no listing shows.
        let partial = server_entry.parent != 0 && !by_pid.contains_key(&server_entry.parent);

        let known_groups: HashSet<u32> = known.iter().map(|p| p.group).collect();
        // While a group has members, no new process gets its number. A live leader that
        // was never seen therefore means that the old group ended.
        let is_reused = |group: &u32| {
            by_pid
                .get(group)
                .is_some_and(|leader| !leader.zombie && !known.contains(&leader.process))
        };
        let mut roots = HashSet::new();
        let mut groups = HashSet::new();
        // Those of the `known` too, because the leader of the session may be gone.
        let mut sessions: HashSet<u32> = known.iter().filter_map(|p| p.session).collect();
        let mut signalled_groups = HashSet::new();
        for entry in &self.entries {
            let Process {
                pid,
                group,
                session,
                ..
            } = entry.process;
            let started_by_server = entry.parent == server && pid == group;
            let remembered = known_groups.contains(&group) && !is_reused(&group);
            if group != own_group && (started_by_server || remembered) {
                roots.insert(pid);
                groups.insert(group);
                sessions.extend(session);
                if started_by_server {
                    signalled_groups.insert(group);
                }
            }
        }
        let descends = |entry: &Entry| {
            lineage(&by_pid, entry, server)
                .find(|e| roots.contains(&e.process.pid) || (e.leads_session && !elevated))
                .is_some_and(|e| roots.contains(&e.process.pid))
        };
        let (mut members, others): (Vec<&Entry>, Vec<&Entry>) = self
            .entries
            .iter()
            .filter(|e| !e.zombie && e.process.group != own_group)
            .partition(|e| groups.contains(&e.process.group) || descends(e));
        members.sort_unstable_by_key(|e| e.process.pid);
        let detached = others
            .into_iter()
            .filter(|e| {
                e.process.session.is_some_and(|s| sessions.contains(&s))
                    || lineage(&by_pid, e, server).any(|a| roots.contains(&a.process.pid))
            })
            .map(|e| e.process.clone())
            .collect();

        // Before `sudo` and `su` accept the password there is only what started them,
        // such as the login shell, and the helpers of the login. Anybody else is running
        // already, even one whose parent is gone.
        let upwards: HashSet<u32> = members
            .iter()
            .filter(|e| e.process.elevates())
            .flat_map(|e| lineage(&by_pid, e, server))
            .map(|e| e.process.pid)
            .collect();
        // `pam_exec` gives its helper a session of its own. The command does not get one
        // from `sudo`, whose monitor is a `sudo` too, nor from the `su` of util-linux to
        // root. The `su` of shadow does give it one: there the command never counts, and
        // the password is not sent again.
        //
        // Whatever the login or its helpers left there still has the real user of the
        // login, and the command has another. A root login cannot be told apart that way.
        let login = by_pid
            .get(&self.own)
            .and_then(|e| e.user)
            .filter(|user| *user != ROOT_USER);
        let changed_user = |entry: &Entry| match (login, entry.user) {
            (Some(login), Some(user)) => user != login,
            _ => true,
        };
        let is_running = |entry: &Entry| {
            let above = || lineage(&by_pid, entry, server);
            let started = if above().any(|e| e.process.elevates()) {
                above()
                    .find(|e| e.leads_session || e.process.elevates())
                    .is_some_and(|e| e.process.elevates())
            } else {
                !upwards.contains(&entry.process.pid)
            };
            !entry.process.elevates()
                && entry.process.program() != "unix_chkpwd"
                && started
                && changed_user(entry)
        };
        let elevation_passed = (!upwards.is_empty()).then(|| members.iter().any(|e| is_running(e)));
        Some(Family {
            processes: members.iter().map(|e| e.process.clone()).collect(),
            detached,
            partial,
            signalled_groups,
            elevation_passed,
        })
    }
}
