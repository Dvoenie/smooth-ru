use super::*;

impl App {
    pub(super) fn find_me(&mut self, ask: bool) {
        if !std::mem::replace(&mut self.finding, true) {
            jobs::place(&self.link, ask);
        }
    }
    pub(super) fn placed(&mut self, p: Fix) {
        self.finding = false;
        if !self.st.cfg.weather.here {
            return;
        }
        self.st.place = Some(p);
        let found = match p {
            Fix::Here { lat, lon, .. } => Some(Town::around(lat, lon)),
            Fix::Unknown => self.st.cfg.weather.found.clone(),
            Fix::Off | Fix::Locked | Fix::Refused => None,
        };
        if self.st.cfg.weather.found != found {
            self.set(|c| c.weather.found = found);
        }
        match p {
            Fix::Off | Fix::Locked => self.later(Tick::Place, 2000),
            Fix::Unknown if self.st.cfg.weather.found.is_none() => self.later(Tick::Weather, 5 * 60_000),
            _ => {}
        }
        self.dirty |= topic::VIEW;
    }
    pub(super) fn ask_weather(&self) {
        if let Some(t) = self.st.cfg.weather.spot() {
            jobs::weather(&self.link, t, self.st.cfg.weather.air);
        }
    }
    pub(super) fn forget_towns(&mut self) {
        self.st.towns.clear();
        self.st.no_towns = "";
        self.dirty |= topic::VIEW;
    }
    pub(super) fn look_for_place(&mut self) {
        if matches!(self.st.place, Some(Fix::Off | Fix::Locked)) && self.window() == Some(&What::Settings(Page::Feeds)) {
            let shut = os::place::closed();
            match shut {
                None => self.find_me(true),
                Some(_) => self.later(Tick::Place, 2000),
            }
            if shut.is_some() && self.st.place != shut {
                self.st.place = shut;
                self.dirty |= topic::VIEW;
            }
        }
    }
    pub(super) fn towns(&mut self, q: String, v: Option<Vec<Town>>) {
        if self.st.draft(Field::Town).trim() == q {
            self.st.no_towns = match &v {
                None => tr("The search does not answer right now"),
                Some(v) if v.is_empty() => tr("No town of that name"),
                _ => "",
            };
            self.st.towns = v.unwrap_or_default();
            self.st.towns_for = q;
            self.dirty |= topic::VIEW;
        }
    }
    pub(super) fn weather_changed(&mut self, was: &Config, now: &Config) {
        let moved = was.weather.spot() != now.weather.spot();
        if moved {
            self.st.weather = None;
        }
        if (&was.weather.town, was.weather.here) != (&now.weather.town, now.weather.here) {
            self.st.place = None;
            if now.weather.here && !was.weather.here {
                self.find_me(true);
            }
            self.forget_towns();
            self.later(Tick::Weather, 0);
        } else if moved || was.weather.air != now.weather.air {
            self.ask_weather();
        }
    }
}
