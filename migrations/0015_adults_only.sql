-- ROME VI is for people 18 and older. Sign-up asks the person to confirm it ("I am 18 or older";
-- no birth date is asked or kept) and records when. Null for accounts made before the question.
ALTER TABLE users ADD COLUMN adult_confirmed_at timestamptz;
