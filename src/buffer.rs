




use std::sync::{Arc, Mutex};
use std::time::Instant;
use std::collections::HashMap;

use crate::models::{BufferedMessage, FlushTrigger};


pub const DEFAULT_FLUSH_THRESHOLD: usize = 10;


pub const DEFAULT_TIMEOUT_SECS: u64 = 30;



















struct GuildBuffer {
    primary: Vec<BufferedMessage>,
    secondary: Vec<BufferedMessage>,
    last_flush: Instant,
    flushing: bool,
}

pub struct MessageBuffer {
    pub primary: Arc<Mutex<Vec<BufferedMessage>>>,
    pub secondary: Arc<Mutex<Vec<BufferedMessage>>>,
    pub last_flush: Arc<Mutex<Instant>>,
    pub flushing: Arc<Mutex<bool>>,
    buffers: Arc<Mutex<HashMap<u64, GuildBuffer>>>,
    flush_threshold: usize,
    timeout_secs: u64,
}

impl MessageBuffer {
    pub fn new() -> Self {
        Self::with_config(DEFAULT_FLUSH_THRESHOLD, DEFAULT_TIMEOUT_SECS)
    }

    pub fn with_config(flush_threshold: usize, timeout_secs: u64) -> Self {
        Self {
            primary: Arc::new(Mutex::new(Vec::new())),
            secondary: Arc::new(Mutex::new(Vec::new())),
            last_flush: Arc::new(Mutex::new(Instant::now())),
            flushing: Arc::new(Mutex::new(false)),
            buffers: Arc::new(Mutex::new(HashMap::new())),
            flush_threshold,
            timeout_secs,
        }
    }

    pub fn add_for_guild(&self, guild_id: u64, message: BufferedMessage, threshold: usize) -> Option<FlushTrigger> {
        if guild_id == 0 {
            let is_flushing = *self.flushing.lock().expect("flushing lock");
            let buffer = if is_flushing {
                &self.secondary
            } else {
                &self.primary
            };

            let mut buf = buffer.lock().expect("buffer lock");
            buf.push(message);

            if buf.len() >= threshold {
                Some(FlushTrigger::CountThreshold)
            } else {
                None
            }
        } else {
            let mut buffers = self.buffers.lock().expect("buffers lock");
            let entry = buffers.entry(guild_id).or_insert_with(|| GuildBuffer {
                primary: Vec::new(),
                secondary: Vec::new(),
                last_flush: Instant::now(),
                flushing: false,
            });

            let dest = if entry.flushing {
                &mut entry.secondary
            } else {
                &mut entry.primary
            };

            dest.push(message);

            if dest.len() >= threshold {
                Some(FlushTrigger::CountThreshold)
            } else {
                None
            }
        }
    }

    pub fn add(&self, message: BufferedMessage) -> Option<FlushTrigger> {
        let guild_id = message.community_id.unwrap_or(0);
        self.add_for_guild(guild_id, message, self.flush_threshold)
    }

    pub fn should_flush(&self) -> Option<FlushTrigger> {
        let last = *self.last_flush.lock().expect("last_flush lock");
        let primary = self.primary.lock().expect("primary lock");

        if primary.is_empty() {
            return None;
        }

        if last.elapsed().as_secs() >= self.timeout_secs {
            Some(FlushTrigger::Timeout)
        } else {
            None
        }
    }

    pub fn get_guilds_needing_flush<F>(&self, get_timeout: F) -> Vec<u64>
    where
        F: Fn(u64) -> u64,
    {
        let buffers = self.buffers.lock().expect("buffers lock");
        let mut needing_flush = Vec::new();
        
        // Also check guild 0 (for tests and global queue compatibility)
        {
            let primary = self.primary.lock().expect("primary lock");
            if !primary.is_empty() {
                let last = *self.last_flush.lock().expect("last_flush lock");
                if last.elapsed().as_secs() >= get_timeout(0) {
                    needing_flush.push(0);
                }
            }
        }

        for (&guild_id, gb) in buffers.iter() {
            if gb.primary.is_empty() {
                continue;
            }
            let timeout_secs = get_timeout(guild_id);
            if gb.last_flush.elapsed().as_secs() >= timeout_secs {
                needing_flush.push(guild_id);
            }
        }
        needing_flush
    }

    pub fn flush_guild(&self, guild_id: u64) -> Vec<BufferedMessage> {
        if guild_id == 0 {
            self.flush()
        } else {
            let mut buffers = self.buffers.lock().expect("buffers lock");
            let Some(gb) = buffers.get_mut(&guild_id) else {
                return Vec::new();
            };

            gb.flushing = true;
            let messages = std::mem::take(&mut gb.primary);
            gb.last_flush = Instant::now();

            gb.primary = std::mem::take(&mut gb.secondary);
            gb.flushing = false;

            messages
        }
    }

    pub fn flush(&self) -> Vec<BufferedMessage> {
        {
            let mut flushing = self.flushing.lock().expect("flushing lock");
            *flushing = true;
        }

        let messages = {
            let mut primary = self.primary.lock().expect("primary lock");
            std::mem::take(&mut *primary)
        };

        {
            let mut last = self.last_flush.lock().expect("last_flush lock");
            *last = Instant::now();
        }

        {
            let mut primary = self.primary.lock().expect("primary lock");
            let mut secondary = self.secondary.lock().expect("secondary lock");
            let mut flushing = self.flushing.lock().expect("flushing lock");

            *primary = std::mem::take(&mut *secondary);
            *flushing = false;
        }

        messages
    }

    pub fn return_messages_to_guild(&self, guild_id: u64, messages: Vec<BufferedMessage>) {
        if guild_id == 0 {
            self.return_messages(messages);
        } else {
            let mut buffers = self.buffers.lock().expect("buffers lock");
            let gb = buffers.entry(guild_id).or_insert_with(|| GuildBuffer {
                primary: Vec::new(),
                secondary: Vec::new(),
                last_flush: Instant::now(),
                flushing: false,
            });

            let mut returned = messages;
            returned.append(&mut gb.primary);
            gb.primary = returned;
        }
    }

    pub fn return_messages(&self, messages: Vec<BufferedMessage>) {
        let mut primary = self.primary.lock().expect("primary lock");
        let mut returned = messages;
        returned.append(&mut *primary);
        *primary = returned;
    }

    pub fn len(&self) -> usize {
        let primary_len = self.primary.lock().expect("primary lock").len();
        let secondary_len = self.secondary.lock().expect("secondary lock").len();
        
        let buffers = self.buffers.lock().expect("buffers lock");
        let map_len: usize = buffers.values().map(|gb| gb.primary.len() + gb.secondary.len()).sum();
        
        primary_len + secondary_len + map_len
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn is_flushing(&self) -> bool {
        *self.flushing.lock().expect("flushing lock")
    }

    pub fn active_guilds(&self) -> Vec<u64> {
        let buffers = self.buffers.lock().expect("buffers lock");
        buffers.keys().cloned().collect()
    }

    pub fn should_flush_guild(&self, guild_id: u64, timeout_secs: u64) -> bool {
        let buffers = self.buffers.lock().expect("buffers lock");
        let Some(gb) = buffers.get(&guild_id) else {
            return false;
        };

        if gb.primary.is_empty() {
            return false;
        }

        gb.last_flush.elapsed().as_secs() >= timeout_secs
    }
}

impl Default for MessageBuffer {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use crate::buffer::MessageBuffer;
    use crate::models::{BufferedMessage, FlushTrigger};
    use chrono::Utc;
    fn create_mock_message(id: u64) -> BufferedMessage {
        BufferedMessage {
            message_id: id,
            content: format!("test message {}", id),
            author_id: 1,
            channel_id: 2,
            community_id: None,
            timestamp: Utc::now(),
        }
    }

    #[test]
    fn add_returns_none_below_threshold() {
        let buffer = MessageBuffer::with_config(10, 30);

        for i in 1..10 {
            let result = buffer.add(create_mock_message(i));
            assert!(result.is_none(), "Should not trigger at {} messages", i);
        }
    }

    #[test]
    fn add_returns_count_threshold_at_limit() {
        let buffer = MessageBuffer::with_config(5, 30);

        for i in 1..5 {
            buffer.add(create_mock_message(i));
        }

        let result = buffer.add(create_mock_message(5));
        assert_eq!(result, Some(FlushTrigger::CountThreshold));
    }

    #[test]
    fn flush_returns_all_messages() {
        let buffer = MessageBuffer::new();

        for i in 1..=5 {
            buffer.add(create_mock_message(i));
        }

        let messages = buffer.flush();
        assert_eq!(messages.len(), 5);
        assert!(buffer.is_empty());
    }

    #[test]
    fn flush_preserves_message_order() {
        let buffer = MessageBuffer::new();

        for i in 1..=3 {
            buffer.add(create_mock_message(i));
        }

        let messages = buffer.flush();
        assert_eq!(messages[0].message_id, 1);
        assert_eq!(messages[1].message_id, 2);
        assert_eq!(messages[2].message_id, 3);
    }

    #[test]
    fn return_messages_prepends() {
        let buffer = MessageBuffer::new();

        buffer.add(create_mock_message(3));
        buffer.return_messages(vec![create_mock_message(1), create_mock_message(2)]);

        let messages = buffer.flush();
        assert_eq!(messages.len(), 3);
        assert_eq!(messages[0].message_id, 1);
        assert_eq!(messages[1].message_id, 2);
        assert_eq!(messages[2].message_id, 3);
    }

    #[test]
    fn should_flush_returns_none_when_empty() {
        let buffer = MessageBuffer::with_config(10, 0); 
        assert!(buffer.should_flush().is_none());
    }

    #[test]
    fn should_flush_returns_timeout_when_elapsed() {
        let buffer = MessageBuffer::with_config(10, 0); 
        buffer.add(create_mock_message(1));

        
        assert_eq!(buffer.should_flush(), Some(FlushTrigger::Timeout));
    }
}

#[cfg(test)]
mod property_tests {
    use crate::buffer::MessageBuffer;
    use crate::models::BufferedMessage;
    use chrono::Utc;
    use proptest::prelude::*;
    fn arb_buffered_message() -> impl Strategy<Value = BufferedMessage> {
        (1u64..1000000, any::<String>(), 1u64..1000000, 1u64..1000000).prop_map(
            |(msg_id, content, author_id, channel_id)| BufferedMessage {
                message_id: msg_id,
                content,
                author_id,
                channel_id,
                community_id: None,
                timestamp: Utc::now(),
            },
        )
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(100))]

        
        
        
        
        
        #[test]
        fn prop_buffer_stores_messages_with_all_fields(msg in arb_buffered_message()) {
            let buffer = MessageBuffer::new();
            let original_id = msg.message_id;
            let original_content = msg.content.clone();
            let original_author = msg.author_id;
            let original_channel = msg.channel_id;

            buffer.add(msg);
            let messages = buffer.flush();

            prop_assert_eq!(messages.len(), 1);
            let stored = &messages[0];

            prop_assert_eq!(stored.message_id, original_id);
            prop_assert_eq!(&stored.content, &original_content);
            prop_assert_eq!(stored.author_id, original_author);
            prop_assert_eq!(stored.channel_id, original_channel);
        }

        
        
        
        
        
        #[test]
        fn prop_double_buffering_no_data_loss(
            initial_msgs in prop::collection::vec(arb_buffered_message(), 1..5),
            during_flush_msgs in prop::collection::vec(arb_buffered_message(), 1..5)
        ) {
            let buffer = MessageBuffer::new();
            let initial_count = initial_msgs.len();
            let during_count = during_flush_msgs.len();

            
            for msg in initial_msgs {
                buffer.add(msg);
            }

            
            {
                let mut flushing = buffer.flushing.lock().unwrap();
                *flushing = true;
            }

            
            for msg in during_flush_msgs {
                buffer.add(msg);
            }

            
            let secondary_count = buffer.secondary.lock().unwrap().len();
            prop_assert_eq!(secondary_count, during_count);

            
            {
                let mut flushing = buffer.flushing.lock().unwrap();
                *flushing = false;
            }

            
            let primary_count = buffer.primary.lock().unwrap().len();
            prop_assert_eq!(primary_count, initial_count);

            
            
            
            prop_assert_eq!(primary_count + secondary_count, initial_count + during_count);
        }

        
        
        
        
        
        #[test]
        fn prop_failed_flush_retains_messages(
            msgs in prop::collection::vec(arb_buffered_message(), 1..10)
        ) {
            let buffer = MessageBuffer::new();
            let original_count = msgs.len();
            let original_ids: Vec<_> = msgs.iter().map(|m| m.message_id).collect();

            
            for msg in msgs {
                buffer.add(msg);
            }

            
            let flushed = buffer.flush();
            prop_assert_eq!(flushed.len(), original_count);

            
            buffer.return_messages(flushed);

            
            let recovered = buffer.flush();
            prop_assert_eq!(recovered.len(), original_count);

            
            for (i, msg) in recovered.iter().enumerate() {
                prop_assert_eq!(msg.message_id, original_ids[i]);
            }
        }
    }
}
