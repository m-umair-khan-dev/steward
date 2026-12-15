---
title: AI assistants, safely
description: Let an AI assistant see the folders you choose, and change them only with your approval.
order: 15.5
section: Tools
---

An AI assistant that speaks the Model Context Protocol (MCP) can work with your files through Steward instead of touching the disk itself. Steward shows it only the folders you choose, and every change it wants to make waits for you.

This is off until you turn it on in **Preferences › Optional › AI assistant gate**.

## Choose the folders

Under the switch, press **Add Folder…** for each folder the assistant may see. Each folder is read-only until you tick **May change** next to it. **Stop sharing** takes a folder off the list.

The assistant never sees:

- anything outside your list;
- secret files, even inside a shared folder: `.ssh`, keyrings, `.gnupg`, `.env` files, private keys, password stores and Steward's own settings.

## Connect the assistant

Point the assistant at the command `steward mcp`. It is the only door: the assistant can list and read files, search, and propose changes, and nothing else.

## Approve the changes

When the assistant wants to move, rename or trash files, or make a folder, Steward shows the plan in its window. Nothing changes until you press **Approve**; **Decline** tells the assistant no.

- Steward never deletes for an assistant. The most it can do is move a file to the Trash.
- Everything one assistant session does is a single <kbd>Ctrl+Z</kbd>, as long as you do nothing else in between.

## See what it asked

**Activity** lists every request an assistant made, newest first, with what was allowed and what was refused and why.

## The honest limit

Steward can only guard the door it provides. If an assistant also has another way to the disk, such as a terminal or its own file tools, Steward cannot stop it. Give the assistant `steward mcp` and nothing else if you want this protection.
