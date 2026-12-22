//! The AI Assistant panel: its connections and its chat.

use crate::*;

/// The AI Assistant panel's chat and connection choices.
#[derive(Default)]
pub(crate) struct AssistantPanel {
    /// The AI Assistant's conversation as shown.
    pub(crate) assistant_lines: Vec<assistant::Line>,
    /// The conversation so far, as (request, answer) turns, for the model.
    pub(crate) assistant_history: Vec<(String, String)>,
    /// What is being typed to the assistant.
    pub(crate) assistant_input: String,
    /// The answer being worked out.
    pub(crate) assistant_busy: Option<std::sync::mpsc::Receiver<(String, Vec<assistant::Line>)>>,
    /// The way of connecting chosen, before it connects.
    pub(crate) assistant_choice: Option<assistant::Provider>,
    /// An API key being typed.
    pub(crate) assistant_key: String,
    /// The models LM Studio offers.
    pub(crate) assistant_models: Vec<String>,
    /// Why connecting did not work.
    pub(crate) assistant_error: Option<String>,
}

impl Curva {
    /// The AI Assistant panel: the choice of model service until one is connected, then the chat.
    /// Where to ask, and whether assistants may work on the model, always show at its foot.
    pub(crate) fn assistant_panel(&mut self, ui: &mut egui::Ui) {
        self.receive_assistant();
        let connection = self.settings.assistant.clone();
        if connection.connected {
            self.chat_heading(ui, &connection);
        }
        ui_kit::over_foot(ui, connection.connected, |ui, part| match part {
            ui_kit::PanelPart::List if connection.connected => self.chat_lines(ui),
            ui_kit::PanelPart::List => self.assistant_connections(ui),
            ui_kit::PanelPart::Foot => {
                if connection.connected {
                    self.ask_box(ui, &connection);
                }
                ui.separator();
                self.agent_status(ui);
                ui_checks::note_spot(ui.ctx(), ("assistant", "foot"), ui.min_rect());
            }
        });
    }

    /// The ways to connect a model, as Serpentine3D offers them, and how to connect an outside
    /// assistant through MCP.
    pub(crate) fn assistant_connections(&mut self, ui: &mut egui::Ui) {
        let title = self.text.render(&Message::new("ui.assistant.connection"));
        let connect = ui_kit::setting_group(ui, title, |ui| {
            self.provider_choice(ui);
            ui.scope(|ui| {
                ui_kit::rows_apart(ui);
                let connect = self.provider_details(ui);
                if let Some(error) = &self.assistant.assistant_error {
                    ui.label(ui_kit::error(error));
                }
                connect
            })
            .inner
        });
        self.mcp_help(ui);
        if let Some((provider, model)) = connect {
            self.settings.assistant = assistant::Connection {
                provider,
                model,
                connected: true,
            };
            self.save_settings();
        }
    }

    /// The kinds of model to connect: ChatGPT, a local model, or one by a key. Choosing a local
    /// model lists the ones running.
    fn provider_choice(&mut self, ui: &mut egui::Ui) {
        let say = |key: &'static str| self.text.render(&Message::new(key));
        let kinds = [
            (assistant::Provider::ChatGpt, "ui.assistant.chatgpt"),
            (assistant::Provider::LmStudio, "ui.assistant.local"),
            (assistant::Provider::OpenAi, "ui.assistant.key"),
        ];
        let words = kinds.map(|(_, key)| say(key));
        // Claude takes a key too, as OpenAI does.
        let chosen = match self.assistant.assistant_choice {
            Some(assistant::Provider::Claude) => Some(assistant::Provider::OpenAi),
            choice => choice,
        };
        let at = kinds.iter().position(|(kind, _)| Some(*kind) == chosen);
        let note = say("ui.assistant.connect");
        let clicked = ui_kit::setting(ui, &say("ui.assistant.model"), Some(&note), |ui| {
            ui_kit::segmented(ui, &words, at.unwrap_or(usize::MAX))
        });
        let Some(index) = clicked else {
            return;
        };
        let provider = kinds[index].0;
        self.assistant.assistant_choice = Some(provider);
        self.assistant.assistant_error = None;
        if provider == assistant::Provider::LmStudio {
            match assistant::local_models() {
                Ok(models) => self.assistant.assistant_models = models,
                Err(error) => self.assistant.assistant_error = Some(error),
            }
        }
    }

    /// What the chosen kind of model needs: signing in to ChatGPT, one of the local models, or a
    /// key. Returns the model to connect, once one is chosen.
    fn provider_details(&mut self, ui: &mut egui::Ui) -> Option<(assistant::Provider, String)> {
        let say = |key: &'static str| self.text.render(&Message::new(key));
        let mut connect = None;
        match self.assistant.assistant_choice {
            Some(assistant::Provider::ChatGpt) => {
                ui.label(say("ui.assistant.chatgpt_note"));
                ui.horizontal(|ui| {
                    if ui.button(say("ui.assistant.sign_in")).clicked()
                        && let Err(error) = assistant::sign_in()
                    {
                        self.assistant.assistant_error = Some(error);
                    }
                    if ui.button(say("ui.assistant.use")).clicked() {
                        connect = Some((
                            assistant::Provider::ChatGpt,
                            assistant::Provider::ChatGpt.standard_model().to_owned(),
                        ));
                    }
                });
            }
            Some(assistant::Provider::LmStudio) => {
                if self.assistant.assistant_models.is_empty() {
                    ui.label(say("ui.assistant.no_models"));
                }
                for model in self.assistant.assistant_models.clone() {
                    if ui.button(&model).clicked() {
                        connect = Some((assistant::Provider::LmStudio, model));
                    }
                }
            }
            Some(provider @ (assistant::Provider::OpenAi | assistant::Provider::Claude)) => {
                connect = self.key_details(ui, provider);
            }
            None => {}
        }
        connect
    }

    /// OpenAI or Claude, and the key for it, kept by the system and never shown. Returns the model
    /// to connect when Use is pressed.
    fn key_details(
        &mut self,
        ui: &mut egui::Ui,
        provider: assistant::Provider,
    ) -> Option<(assistant::Provider, String)> {
        let say = |key: &'static str| self.text.render(&Message::new(key));
        ui.horizontal(|ui| {
            let mut claude = provider == assistant::Provider::Claude;
            ui_kit::either(ui, &mut claude, ["OpenAI".to_owned(), "Claude".to_owned()]);
            let choice = if claude {
                assistant::Provider::Claude
            } else {
                assistant::Provider::OpenAi
            };
            self.assistant.assistant_choice = Some(choice);
        });
        ui.add(
            ui_kit::field(&mut self.assistant.assistant_key)
                .password(true)
                .hint_text(say("ui.assistant.key_hint")),
        );
        if !ui.button(say("ui.assistant.use")).clicked() {
            return None;
        }
        let provider = self.assistant.assistant_choice.unwrap_or(provider);
        if !self.assistant.assistant_key.trim().is_empty() {
            if let Err(error) = assistant::set_key(provider, self.assistant.assistant_key.trim()) {
                self.assistant.assistant_error = Some(error);
            }
            self.assistant.assistant_key.clear();
        }
        Some((provider, provider.standard_model().to_owned()))
    }

    /// How to connect an outside assistant through MCP: the steps and the settings to copy.
    fn mcp_help(&self, ui: &mut egui::Ui) {
        let say = |key: &'static str| self.text.render(&Message::new(key));
        egui::CollapsingHeader::new(say("ui.assistant.mcp")).show(ui, |ui| {
            ui.label(say("ui.assistant.mcp_steps"));
            let mut settings = assistant::mcp_settings();
            ui.add(
                egui::TextEdit::multiline(&mut settings)
                    .code_editor()
                    .desired_rows(5)
                    .desired_width(f32::INFINITY),
            );
            if ui.button(say("ui.assistant.copy")).clicked() {
                ui.ctx().copy_text(assistant::mcp_settings());
            }
        });
    }

    /// The box to ask in.
    fn ask_box(&mut self, ui: &mut egui::Ui, connection: &assistant::Connection) {
        let mut send = false;
        ui.horizontal(|ui| {
            let field = ui.add(
                ui_kit::field(&mut self.assistant.assistant_input)
                    .hint_text(self.text.render(&Message::new("ui.assistant.ask")))
                    .desired_width(ui.available_width() - 60.0),
            );
            send |= field.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
            send |= ui
                .add_enabled(
                    self.assistant.assistant_busy.is_none(),
                    egui::Button::new(self.text.render(&Message::new("ui.assistant.send"))),
                )
                .clicked();
        });
        if send
            && self.assistant.assistant_busy.is_none()
            && !self.assistant.assistant_input.trim().is_empty()
        {
            self.ask_assistant(ui, connection.clone());
        }
    }

    /// The model connected, with buttons to change it and to start a new conversation.
    fn chat_heading(&mut self, ui: &mut egui::Ui, connection: &assistant::Connection) {
        ui.horizontal(|ui| {
            ui.label(ui_kit::quiet(format!(
                "{} · {}",
                connection.provider.label(),
                connection.model
            )));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let say = |key: &'static str| self.text.render(&Message::new(key));
                let change = say("ui.assistant.change");
                if ui_kit::icon_button(ui, "list.change", ui_kit::ROW, &change).clicked() {
                    self.settings.assistant.connected = false;
                    self.save_settings();
                }
                let new = self.text.render(&Message::new("ui.assistant.new"));
                if ui_kit::icon_button(ui, "list.add", ui_kit::ROW, &new).clicked() {
                    self.assistant.assistant_lines.clear();
                    self.assistant.assistant_history.clear();
                }
            });
        });
    }

    /// The conversation so far, and a note while the assistant is thinking.
    fn chat_lines(&self, ui: &mut egui::Ui) {
        for line in &self.assistant.assistant_lines {
            match line {
                assistant::Line::User(text) => {
                    ui.label(ui_kit::strong(text));
                }
                assistant::Line::Assistant(text) => {
                    ui.label(text);
                }
                assistant::Line::Tool(name) => {
                    ui.label(ui_kit::quiet(format!("· {name}")));
                }
                assistant::Line::Error(text) => {
                    ui.label(ui_kit::error(text));
                }
            }
        }
        if self.assistant.assistant_busy.is_some() {
            ui.label(ui_kit::quiet(
                self.text.render(&Message::new("ui.assistant.thinking")),
            ));
        }
    }

    /// Sends what was typed to the assistant, which answers on its own thread.
    fn ask_assistant(&mut self, ui: &egui::Ui, connection: assistant::Connection) {
        let request = std::mem::take(&mut self.assistant.assistant_input);
        self.assistant
            .assistant_lines
            .push(assistant::Line::User(request.clone()));
        // The assistant works on the model through Agent access.
        self.agent_on = true;
        let history = self.assistant.assistant_history.clone();
        let (sender, receiver) = std::sync::mpsc::channel();
        let repaint = ui.ctx().clone();
        std::thread::spawn(move || {
            let lines = assistant::answer(&connection, &history, &request);
            let _ = sender.send((request, lines));
            repaint.request_repaint();
        });
        self.assistant.assistant_busy = Some(receiver);
    }

    /// Takes the assistant's answer when it comes.
    pub(crate) fn receive_assistant(&mut self) {
        if let Some(receiver) = &self.assistant.assistant_busy
            && let Ok((request, lines)) = receiver.try_recv()
        {
            self.assistant.assistant_busy = None;
            let reply = lines
                .iter()
                .filter_map(|line| match line {
                    assistant::Line::Assistant(text) => Some(text.clone()),
                    _ => None,
                })
                .collect::<Vec<_>>()
                .join("\n");
            self.assistant.assistant_history.push((request, reply));
            self.assistant.assistant_lines.extend(lines);
        }
    }
}
