import { Search } from "lucide-react";
import { useState, type ReactNode } from "react";
import { Button, PageHeader } from "../../src/ui";
import { Own } from "./parts";
import type { Go } from "./main";

type Page = Parameters<Go>[0];
interface Topic { title: string; words: string; page?: Page; steps: ReactNode[]; note?: ReactNode }

/** Written for someone who has never used any of this. Each step is one thing to do. */
const TOPICS: { group: string; topics: Topic[] }[] = [
  { group: "Start", topics: [
    { title: "Find your way around", words: "home desktop window bar search application open", steps: ["The home symbol at the left end of the bar always brings you back to this screen.", "On Home, choose an application to open it, or type its name in the search field and press Enter.", "Open windows are in the bar. Choose one there to bring it to the front.", "The three symbols at a window's top right make it small, large, or close it."] },
    { title: "Connect to Wi-Fi, 2.4 or 5 GHz", words: "wifi internet network join password band 5g 2.4 wireless", page: "wifi", steps: ["Open Wi-Fi and choose Look for networks.", "Find yours in the list and choose Join.", "Type its password.", "Leave Band on Automatic, or choose: 5 GHz is faster nearby, 2.4 GHz reaches further.", "To change the band later, choose Change band next to the connected network. You don't need the password again."], note: "“5G” on phones is something else: it needs a modem and a SIM card, which this computer doesn't have." },
    { title: "See or delete saved Wi-Fi passwords", words: "saved wifi password forget delete show remember", page: "saved", steps: ["Open Saved Wi-Fi. It lists every network this computer remembers.", "Choose Show password to see one. It hides again after 30 seconds.", "Choose Delete to forget a network and its password. This computer then no longer joins it by itself."], note: "Anyone who uses this computer while you are logged in can see them too." },
    { title: "Find and manage files", words: "files folder explorer copy move delete usb trash", steps: ["Choose Files on Home, or press Super and E.", "Folders you use often are on the left. A USB stick appears there too when you plug it in.", "Double-click opens a folder or file. The arrows at the top go back, forward and up.", "Right-click a file to copy, rename or delete it. Deleted files go to the Trash first."] },
    { title: "Get more apps", words: "app store install download localsend flathub game remove uninstall", page: "market", steps: ["Connect to the internet and open Get apps.", "Search for an app, such as LocalSend, or choose a kind.", "Choose Get. It shows how much space it needs and what it may do.", "Choose Install. A window opens and shows the progress. The first time, it asks for your password.", "Open it from there, or from Home. To remove it, choose the bin next to Open."], note: "The first app from All apps also needs about 2 GB of shared parts. Small and quick lists apps that need far less, LocalSend among them." },
    { title: "Get updates and drivers", words: "update upgrade driver firmware lubuntu ubuntu security", page: "settings", steps: ["Connect to the internet, open Settings and choose Check for updates.", "Type your password in the window that opens.", "Read what would change and how much space it needs, then press Y and Enter."], note: "Keep the charger connected and don't close the window while it works." },
    { title: "Change the wallpaper", words: "wallpaper background picture theme look", page: "settings", steps: ["Open Settings and choose a picture under Wallpaper.", "To add your own, put pictures in the folder Wallpapers, inside Pictures."] },
    { title: "Set the clock", words: "time date clock wrong zone", page: "settings", steps: ["Connect to the internet. The clock then sets itself.", "Without internet, open Settings and choose Set next to Date and time."], note: "With a wrong clock, websites and downloads are refused, and assessments don't start." },
    { title: "Get a browser", words: "brave browser internet web firefox", page: "home", steps: ["Firefox is already here.", "For Brave, connect to the internet, choose Get Brave on Home, and type your password when it asks."] },
  ] },
  { group: "Tools", topics: [
    { title: "See how this computer is doing", words: "dashboard cpu memory battery temperature storage slow", page: "dashboard", steps: ["Open Dashboard. The graph shows the last two minutes of processor use.", "Look under Needs attention for services that failed and devices without a driver."] },
    { title: "Check a device you plugged in", words: "usb hardware driver device plug", page: "hardware", steps: ["Open Hardware and plug the device in. It appears within a few seconds.", "Working means a driver runs it. No driver means this system can't use it yet."] },
    { title: "Find out why the internet doesn't work", words: "internet network slow router dns broken connection", page: "network", steps: ["Open Network and choose Check connection.", "Read the list from the top. The first step that isn't green is where the problem is, and it says what to do.", "If websites don't open because of a DNS error, choose Use public name servers."] },
    { title: "Find Bluetooth devices", words: "bluetooth headphones speaker pair", page: "bluetooth", steps: ["Make the other device visible, usually by holding its pairing button.", "Open Bluetooth and choose Look for devices."], note: "This only lists them. To pair one, use the Bluetooth settings among the applications." },
    { title: "Set up and protect a router", words: "router routerdeck wifi openwrt firmware", page: "home", steps: ["Choose Routers on Home. The first time, this installs RouterDeck.", "Connect the router with a cable. RouterDeck finds out what it is and leads you from there."], note: "Without internet, send RouterDeck-1.4.0-linux.deb to this computer's home folder with the Workstation app first. It can replace the firmware of a Netgear R8000 and some other Netgear models from here, over the cable. For others it leads you step by step, or says that a router should keep its own firmware. It can also control Linksys routers that keep their own firmware." },
  ] },
  { group: "Checks that need permission", topics: [
    { title: "Write down what you may check", words: "assessment permission scope authorization", page: "assessments", steps: ["Open Assessments and choose New assessment.", "Enter who owns the systems, who allowed it, and the targets. For your own home network, that is you, and a target such as 192.168.1.0/24.", "Set the time, confirm, and save."], note: "Only check what is yours, or what its owner allowed in writing." },
    { title: "See what is in your network", words: "discovery devices scan ports services inventory", page: "inventory", steps: ["Make an assessment that allows Discovery.", "Open Discovery, choose the target, and choose Take inventory.", "Read the findings. Each says why it matters and what to do."] },
    { title: "Check a website of yours", words: "website https certificate security headers", page: "website", steps: ["Make an assessment that allows Website, with the site's name as target.", "Open Website and choose Check website."] },
    { title: "Save a report", words: "report evidence export html", page: "reports", steps: ["Choose Save report next to a result, or on the assessment for all of its results.", "Find it in the folder Multitool reports in your home folder. It opens in any browser."] },
  ] },
  { group: "Your main PC", topics: [
    { title: "Reach this computer from your PC", words: "workstation remote pc cable files terminal pair", steps: ["Connect both with an Ethernet cable, or join the same Wi-Fi.", "On the PC, open Claude Remote Workstation, then Devices. This computer connects by itself.", "Choose Open for its files, a terminal and its state."], note: "For a new pairing code, open Workstation Agent among the applications here." },
  ] },
  { group: "If something is wrong", topics: [
    { title: "Set up another computer like this one", words: "copy clone second chromebook setup file same usb", page: "settings", steps: ["Open Settings and choose Make setup file.", "Copy hackos-setup.sh from your home folder to a USB stick.", "On the other Lubuntu computer, connect to the internet and copy the file to its home folder.", <>Open a terminal there and type <code>bash hackos-setup.sh</code></>, "Type that computer's password once, wait until it says Done, and restart."], note: "Your passwords, Wi-Fi networks and files are not in it. For your main PC, pair the second computer there separately." },
    { title: "Go back to Lubuntu's own desktop", words: "lubuntu remove undo old desktop uninstall", steps: ["Once: log out, and choose Lubuntu under Session at the top left of the login screen.", <>For good: open the terminal and type <code>bash ~/install-multitool-os.sh remove</code></>], note: "Your files, applications and results stay." },
    { title: "What repairs itself", words: "repair automatic clock dns wifi battery sign in portal hotel school", page: "network", steps: ["After joining a network, and every few minutes, HackOS checks the connection by itself.", "It corrects a wrong clock, uses public name servers while the network's own don't answer, and connects again if nothing gets through.", "If a network wants you to sign in, as in hotels and schools, Home says so. Choose that message to open its page.", "Open Network to see what was repaired."], note: "It can't help with a wrong Wi-Fi password, a network that blocks this computer, or a signal that is too weak. With a worn battery, keep the charger connected: without it, the computer can switch off at any moment." },
    { title: "The home screen is gone or frozen", words: "frozen stuck black screen crash", steps: ["Press Super and D together. Super is the key with the search symbol on a Chromebook.", "Wait ten seconds: a closed home screen opens again by itself.", "Otherwise press Ctrl, Alt and T for a terminal, type reboot, and press Enter."] },
  ] },
];
const KEYS = [["Super + D", "Home"], ["Super + T", "Terminal"], ["Super + E", "Files"], ["Super + Left or Right", "Window to one half"], ["Super + Up", "Window to full size"], ["Alt + Tab", "Next window"], ["Alt + F4", "Close the window"]];
const FEATURES: [string, string][] = [
  ["Home", "Applications with search, favorites, connection and battery at a glance, power menu"],
  ["Get apps", "Thousands of applications from Flathub, and small ones from Ubuntu, with size and permissions"],
  ["Dashboard", "Processor graph, memory, storage, battery and its wear, temperatures, failed services"],
  ["Hardware", "USB and PCI devices with their drivers, and what this computer can and can't do"],
  ["Wi-Fi", "Networks at 2.4 and 5 GHz, signal, channels, protection, advice, joining, choice of band"],
  ["Saved Wi-Fi", "Remembered networks: show a password, or delete a network with it"],
  ["Bluetooth", "Adapter, devices nearby, their type and signal"],
  ["Network", "Interfaces, addresses, speed, and a check from the cable to the internet"],
  ["Discovery", "Devices and 16 common services in a network you may check"],
  ["Website", "Certificate, encryption, headers, cookies and redirect of a site you may check"],
  ["Routers", "RouterDeck: set up, protect and understand your routers"],
  ["Assessments", "Who allowed what, where and when. Active checks can't go beyond it"],
  ["Reports", "Results with checksums, reports as files, and a log"],
  ["Settings", "Wallpaper, volume, brightness, clock, light and dark, seven themes"],
  ["Self-repair", "Corrects the clock, name lookups and stuck Wi-Fi by itself, and says when a network wants a sign-in"],
  ["Copy", "One file that makes another Lubuntu computer the same"],
  ["Desktop", "Bar, window snapping, files, terminal, Firefox, Brave with one choice"],
  ["Main PC", "Files, terminal and monitoring from the Workstation app, by cable or Wi-Fi"],
];

export function HelpPage({ go }: { go: Go }) {
  const [query, setQuery] = useState("");
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  const groups = TOPICS.map((group) => ({ ...group, topics: group.topics.filter((topic) => words.every((word) => `${topic.title} ${topic.words}`.toLowerCase().includes(word))) })).filter((group) => group.topics.length);
  return (
    <>
      <Own name="help" className="sticker corner" />
      <PageHeader title="Help"><label className="search"><Search aria-hidden /><input type="search" placeholder="What do you want to do?" aria-label="Search the help" value={query} onChange={(e) => setQuery(e.target.value)} /></label></PageHeader>
      {!groups.length && <p>Nothing about “{query}”. Try one word, such as wifi or battery.</p>}
      {groups.map((group) => (
        <section key={group.group} className="help-group">
          <h2>{group.group}</h2>
          {group.topics.map((topic) => (
            <details key={topic.title} open={words.length > 0 && groups.length === 1 && group.topics.length === 1 ? true : undefined}>
              <summary>{topic.title}</summary>
              <ol>{topic.steps.map((step, i) => <li key={i}>{step}</li>)}</ol>
              {topic.note && <p className="hint">{topic.note}</p>}
              {topic.page && <Button onClick={() => go(topic.page!)}>Go there</Button>}
            </details>
          ))}
        </section>
      ))}
      {!words.length && (
        <>
          <section className="help-group"><h2>Keys</h2><dl className="wide">{KEYS.map(([key, what]) => <div key={key}><dt>{key}</dt><dd>{what}</dd></div>)}</dl></section>
          <section className="help-group"><h2>Everything it can do</h2><dl className="wide">{FEATURES.map(([name, what]) => <div key={name}><dt>{name}</dt><dd>{what}</dd></div>)}</dl></section>
        </>
      )}
    </>
  );
}
